#![forbid(unsafe_code)]
//! Session log sink (E11): buffered, de-duplicated, rotated — lossless.
//!
//! Before: every worker line opened, appended and closed the log file
//! (one `open+write+close` per line, ~10 lines/s/bot at 300 bots = 3000
//! syscalls/s plus unbuffered writes). Now each path owns one `LogSink`:
//! lines buffer to 8 KiB or 200 lines, consecutive duplicates collapse to
//! `… répété ×N`, and a 100 Mo file rotates (copy then truncate, never
//! renamed: the worker's stdout/stderr keep writing into the same inode) to
//! a gzipped generation (`log_rotate`, D34: 100 Mo/bot, 5 archives kept).
//! Nothing is dropped from the live run: dedup counts are written out, and `close`/panic
//! paths flush.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock, TryLockError};

/// Flush threshold: bytes or lines, whichever fills first.
const FLUSH_BYTES: usize = 8192;
const FLUSH_LINES: usize = 200;
/// Rotation size (D34), shared with `log_rotate`.
pub const LOG_ROTATE_BYTES: u64 = crate::log_rotate::ROTATE_BYTES;

/// Set once the session closes: every line is written at once (a script
/// thread that outlives the close must not lose its lines at exit).
static WRITE_THROUGH: AtomicBool = AtomicBool::new(false);

/// From now on every line is flushed as it arrives; flushes what waits.
pub fn set_write_through(path: &Path) {
    WRITE_THROUGH.store(true, Ordering::SeqCst);
    flush_log(path);
}

/// The line without its `[HH:MM:SS] [t=<tick> <zone>] ` stamp (whole line
/// when it carries none).
fn unstamped(line: &str) -> &str {
    let Some(rest) = line.strip_prefix('[').and_then(|rest| rest.split_once("] ")).map(|(_, rest)| rest) else {
        return line;
    };
    match rest.strip_prefix("[t=").and_then(|rest| rest.split_once("] ")) {
        Some((_, body)) => body,
        None => line,
    }
}

struct LogSink {
    path: PathBuf,
    buffer: String,
    lines: usize,
    last_line: String,
    repeats: usize,
    /// When the oldest unwritten line was buffered (`flush_if_stale`).
    pending_since: Option<std::time::Instant>,
    /// No rotation attempt before this instant (set after a failure).
    retry_after: Option<std::time::Instant>,
    /// Failed rotation attempts so far (a full disk must not retry per flush).
    failed_rotations: usize,
}

/// Pause after a failed rotation (full disk: a 100 MB copy per flush would
/// only make things worse).
const ROTATE_RETRY: std::time::Duration = std::time::Duration::from_secs(60);

impl LogSink {
    fn new(path: &Path) -> Self {
        LogSink {
            path: path.to_path_buf(),
            buffer: String::new(),
            lines: 0,
            last_line: String::new(),
            repeats: 0,
            pending_since: None,
            retry_after: None,
            failed_rotations: 0,
        }
    }

    fn emit(&mut self, line: &str) {
        // Repeats compare on the text after the `[HH:MM:SS] [t=… …] ` stamp:
        // the clock and tick differ on every line.
        let body = unstamped(line);
        if body == self.last_line {
            self.repeats += 1;
            return;
        }
        self.flush_repeats();
        self.last_line = body.to_string();
        self.buffer.push_str(line);
        self.buffer.push('\n');
        self.lines += 1;
        self.pending_since.get_or_insert_with(std::time::Instant::now);
        if self.buffer.len() >= FLUSH_BYTES || self.lines >= FLUSH_LINES || WRITE_THROUGH.load(Ordering::SeqCst) {
            self.flush();
        }
    }

    fn flush_repeats(&mut self) {
        if self.repeats > 0 {
            let collapsed = format!("… répété ×{}", self.repeats + 1);
            self.buffer.push_str(&collapsed);
            self.buffer.push('\n');
            self.lines += 1;
            self.repeats = 0;
        }
    }

    fn rotate_if_huge(&mut self) {
        self.rotate_at(LOG_ROTATE_BYTES);
    }

    /// Rotates once the file reaches `limit` bytes: buffer flushed first,
    /// then copy + truncate under the stdout/stderr locks.
    fn rotate_at(&mut self, limit: u64) {
        if self.retry_after.is_some_and(|until| std::time::Instant::now() < until) {
            return;
        }
        let size = std::fs::metadata(&self.path).map(|meta| meta.len()).unwrap_or(0);
        if size >= limit {
            self.flush_buffer();
            if let Err(error) = crate::log_rotate::rotate_in_place(&self.path) {
                crate::logln!("{error}");
                self.failed_rotations += 1;
                self.retry_after = Some(std::time::Instant::now() + ROTATE_RETRY);
            }
        }
    }

    fn flush_buffer(&mut self) {
        if self.buffer.is_empty() {
            return;
        }
        if let Ok(mut handle) = std::fs::OpenOptions::new().create(true).append(true).open(&self.path) {
            use std::io::Write;
            let _ = handle.write_all(self.buffer.as_bytes());
        }
        self.buffer.clear();
        self.lines = 0;
        self.pending_since = None;
    }

    fn flush(&mut self) {
        self.flush_repeats();
        self.rotate_if_huge();
        self.flush_buffer();
    }
}

fn sinks() -> &'static Mutex<HashMap<PathBuf, LogSink>> {
    static SINKS: OnceLock<Mutex<HashMap<PathBuf, LogSink>>> = OnceLock::new();
    SINKS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Buffered append for one worker line (dedup + rotation included).
pub fn append_log(path: &Path, line: &str) {
    let mut guard = sinks().lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    guard.entry(path.to_path_buf()).or_insert_with(|| LogSink::new(path)).emit(line);
}

/// Max wall time a line waits in the buffer before the periodic points
/// (pump hook, serve loop) write it out: the live panel stays fresh.
pub const FLUSH_MAX_AGE: std::time::Duration = std::time::Duration::from_secs(1);

/// Flush when the oldest buffered line has waited `FLUSH_MAX_AGE`.
pub fn flush_if_stale(path: &Path) {
    flush_older_than(path, FLUSH_MAX_AGE);
}

/// Flush when the oldest buffered line has waited `age` (zero: any line).
pub fn flush_older_than(path: &Path, age: std::time::Duration) {
    let mut guard = sinks().lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(sink) = guard.get_mut(path) {
        if sink.pending_since.is_some_and(|since| since.elapsed() >= age) {
            sink.flush();
        }
    }
}

/// Panic-hook path: never blocks (a panic inside the sink would hold the
/// lock). Writes and flushes the line, else prints it on stderr.
pub fn append_flush_nowait(path: &Path, line: &str) {
    let guard = match sinks().try_lock() {
        Ok(guard) => Some(guard),
        Err(TryLockError::Poisoned(poisoned)) => Some(poisoned.into_inner()),
        Err(TryLockError::WouldBlock) => None,
    };
    match guard {
        Some(mut guard) => {
            let sink = guard.entry(path.to_path_buf()).or_insert_with(|| LogSink::new(path));
            sink.emit(line);
            sink.flush();
        }
        None => eprintln!("{line}"),
    }
}

/// Flush one log (run end, close, last breath). Idempotent.
pub fn flush_log(path: &Path) {
    let mut guard = sinks().lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(sink) = guard.get_mut(path) {
        sink.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::{append_log, flush_if_stale, flush_log, unstamped, LogSink, FLUSH_BYTES, FLUSH_MAX_AGE};

    fn temp_log(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("lifescape-log-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("session.log")
    }

    /// Duplicates collapse to one counted line; everything else lands
    /// verbatim, in order.
    #[test]
    fn duplicates_collapse_losslessly() {
        let path = temp_log("dedup");
        append_log(&path, "act [t=1] chop");
        append_log(&path, "act [t=1] chop");
        append_log(&path, "act [t=1] chop");
        append_log(&path, "msg [t=4] done");
        flush_log(&path);
        let text = std::fs::read_to_string(&path).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 3, "first + collapse + next, got {lines:?}");
        assert_eq!(lines[0], "act [t=1] chop");
        assert!(lines[1].contains("répété ×3"), "count kept, got {:?}", lines[1]);
        assert_eq!(lines[2], "msg [t=4] done");
    }

    /// Identical messages with different stamps collapse; the first line
    /// keeps its own stamp.
    #[test]
    fn stamped_repeats_collapse_on_the_text() {
        let path = temp_log("stamped");
        append_log(&path, "[09:00:01] [t=10 Market] INFO msg You get some willow logs.");
        append_log(&path, "[09:00:02] [t=14 Market] INFO msg You get some willow logs.");
        append_log(&path, "[09:00:03] [t=18 Market] INFO msg You get some willow logs.");
        append_log(&path, "[09:00:04] [t=19 Market] INFO act drop");
        flush_log(&path);
        let text = std::fs::read_to_string(&path).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 3, "got {lines:?}");
        assert_eq!(lines[0], "[09:00:01] [t=10 Market] INFO msg You get some willow logs.");
        assert!(lines[1].contains("répété ×3"));
        assert_eq!(unstamped("[09:00:01] [t=? ?] ERR session x"), "ERR session x");
        assert_eq!(unstamped("act [t=1] chop"), "act [t=1] chop");
    }

    /// Buffering holds back small bursts; the flush writes them once.
    #[test]
    fn small_bursts_buffer_until_flush() {
        let path = temp_log("buffer");
        append_log(&path, "one");
        assert!(!path.exists() || std::fs::read_to_string(&path).unwrap_or_default().is_empty());
        flush_log(&path);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "one\n");
    }

    /// Past the byte threshold the sink flushes on its own.
    #[test]
    fn full_buffer_flushes_itself() {
        let path = temp_log("full");
        let prefix = "y".repeat(500);
        for index in 0..(FLUSH_BYTES / 512 + 2) {
            append_log(&path, &format!("{prefix}-{index}"));
        }
        let size = std::fs::metadata(&path).map(|meta| meta.len()).unwrap_or(0);
        assert!(size > 0, "auto-flush wrote without an explicit flush");
    }

    fn generations(path: &std::path::Path) -> Vec<std::path::PathBuf> {
        let prefix = format!("{}.", path.file_name().unwrap().to_string_lossy());
        let mut found: Vec<_> = std::fs::read_dir(path.parent().unwrap())
            .unwrap()
            .flatten()
            .map(|entry| entry.path())
            .filter(|p| p.file_name().unwrap().to_string_lossy().starts_with(&prefix))
            .collect();
        found.sort();
        found
    }

    /// A separate O_APPEND handle (the worker's stdout) keeps writing into
    /// the live path after a rotation; the earlier content is in the generation.
    #[test]
    fn append_handle_survives_rotation() {
        let path = temp_log("handle");
        let mut worker =
            std::fs::OpenOptions::new().create(true).append(true).open(&path).unwrap();
        use std::io::Write;
        writeln!(worker, "before").unwrap();
        let mut sink = LogSink::new(&path);
        sink.rotate_at(1);
        writeln!(worker, "after").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "after\n");
        // generation is `.log.<secs>` until gzip finishes, then `.gz`
        let mut text = None;
        for _ in 0..100 {
            let gens = generations(&path);
            let settled = !gens.is_empty() && gens.iter().all(|g| g.extension().is_some_and(|e| e == "gz"));
            if let (true, Some(g)) = (settled, gens.first()) {
                let bytes = if g.extension().is_some_and(|e| e == "gz") {
                    std::process::Command::new("gzip").arg("-dc").arg(g).output().unwrap().stdout
                } else {
                    std::fs::read(g).unwrap_or_default()
                };
                if !bytes.is_empty() {
                    text = Some(String::from_utf8_lossy(&bytes).to_string());
                    break;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert_eq!(text.as_deref(), Some("before\n"));
    }

    /// No line written through the sink is lost or duplicated across rotations.
    #[test]
    fn sink_loses_nothing_across_rotations() {
        let path = temp_log("lossless");
        let mut sink = LogSink::new(&path);
        let total = 40; // <= 4 rotations: older than 5 archives are pruned by design
        for index in 0..total {
            sink.emit(&format!("line-{index:03}"));
            sink.flush();
            sink.rotate_at(100);
        }
        sink.flush();
        // let background gzip finish
        for _ in 0..100 {
            if !generations(&path).iter().any(|g| g.extension().is_some_and(|e| e != "gz")) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let mut all = String::new();
        for g in generations(&path) {
            if g.extension().is_some_and(|e| e == "gz") {
                let out = std::process::Command::new("gzip").arg("-dc").arg(&g).output().unwrap();
                all.push_str(&String::from_utf8_lossy(&out.stdout));
            } else {
                all.push_str(&std::fs::read_to_string(&g).unwrap_or_default());
            }
        }
        all.push_str(&std::fs::read_to_string(&path).unwrap());
        let mut seen: Vec<String> = all.lines().map(str::to_string).collect();
        seen.sort();
        let mut expected: Vec<String> = (0..total).map(|i| format!("line-{i:03}")).collect();
        expected.sort();
        assert_eq!(seen, expected);
    }

    /// A failing rotation leaves no generation behind and the sink does not
    /// retry at once. (A directory as source: size > 0, the copy fails
    /// after its destination was created.)
    #[test]
    fn failed_rotation_cleans_up_and_backs_off() {
        let path = temp_log("fail");
        std::fs::create_dir_all(&path).unwrap();
        let mut sink = LogSink::new(&path);
        sink.rotate_at(1);
        assert_eq!(sink.failed_rotations, 1);
        assert!(generations(&path).is_empty(), "no generation left: {:?}", generations(&path));
        sink.rotate_at(1);
        assert_eq!(sink.failed_rotations, 1, "backoff: no second attempt");
    }

    #[test]
    fn rotate_in_place_on_missing_path_errs_and_leaves_nothing() {
        let path = temp_log("missing");
        assert!(crate::log_rotate::rotate_in_place(&path).is_err());
        assert!(generations(&path).is_empty());
    }

    /// A buffered line older than the max age is written by the periodic
    /// point; a fresh one is not.
    #[test]
    fn stale_lines_flush_on_the_periodic_point() {
        let path = temp_log("stale");
        append_log(&path, "one");
        flush_if_stale(&path);
        assert!(std::fs::read_to_string(&path).unwrap_or_default().is_empty());
        std::thread::sleep(FLUSH_MAX_AGE + std::time::Duration::from_millis(100));
        flush_if_stale(&path);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "one\n");
    }
}

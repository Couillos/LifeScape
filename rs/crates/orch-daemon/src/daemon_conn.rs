#![forbid(unsafe_code)]
//! Worker connections (split from daemon.rs, same behavior): bounded
//! unix connect, the JSON round-trip, live-binary resolution and log tail.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::time::Duration;

use lifescape_json::{self as json, Value, object};
use crate::daemon::Orchestrator;
use crate::worker_call::CallError;
use crate::paths;

/// Bounded unix connect: the blocking `connect` runs on a reused helper
/// thread (lot 4.5) and the caller waits at most `timeout`. A wedged listener
/// (backlog full, nobody accepting) can no longer park the caller
/// forever; the helper thread is reaped when the worker dies (the
/// caller kills it on timeout, which unblocks the connect).
/// E14: a missing socket fails before spawning that thread — a dead
/// worker needs no connexion attempt at all (same error as a refused
/// connect, handled by the caller).
fn connect_worker(
    sock_path: &std::path::Path,
    timeout: Duration,
) -> Result<UnixStream, CallError> {
    if !sock_path.exists() {
        return Err(CallError::Unreachable(format!("session unreachable (no socket at {})", sock_path.display())));
    }
    let path = sock_path.to_path_buf();
    // Lot 4.5: reused helper threads (`bounded_call`), no thread per call.
    crate::bounded_call::run_bounded(timeout, move || {
        UnixStream::connect(&path).map_err(|error| CallError::Unreachable(format!("session unreachable: {error}")))
    })
    .unwrap_or_else(|| Err(CallError::TimedOut("connect timed out (wedged session)".to_string())))
}

impl Orchestrator {
    /// One JSON round-trip to the session worker. The connect itself
    /// is bounded (helper thread + timeout, reaped on worker death):
    /// a socket nobody accepts never parks the supervisor, the brain,
    /// or a CLI command. A timed-out connect kills the worker on the
    /// spot — it cannot serve anyone — and clean recovery follows.
    /// One connexion per call by design (E14): the worker answers one
    /// frame per connexion, so persistence needs its serve loop, and
    /// these calls are operator-paced, never steady-state traffic
    /// (pushes ride the persistent hub, plans the single `plan` op).
    ///
    /// Lot 5.9: a worker that announced a durable channel (its hello said
    /// so) is called on its heartbeat stream: no connection, no thread, no
    /// wait on its accept loop (100 ms to 1 s). Without a durable
    /// connection (old worker, daemon just restarted and the worker not
    /// yet redialled, write failure) nothing was sent and the per-call path
    /// below answers exactly as before; a durable call that failed after
    /// the command left (no answer in time) is NOT retried
    /// there: the command may have run.
    pub(crate) fn send_worker(&self, account: &str, request: &Value, timeout: Duration) -> Result<Value, CallError> {
        match crate::push_hub::durable_call(account, request, timeout) {
            crate::push_hub::Durable::Reply(reply) => return Ok(reply),
            crate::push_hub::Durable::Failed(error) => return Err(error),
            crate::push_hub::Durable::Unavailable => {}
        }
        self.send_worker_per_call(account, request, timeout)
    }

    /// The per-call path: one connection, one frame, one reply (E14); the
    /// fallback of `send_worker` while the durable channel is down.
    fn send_worker_per_call(&self, account: &str, request: &Value, timeout: Duration) -> Result<Value, CallError> {
        let (sock_path, _ready) = paths::session_paths(account);
        let stream = match connect_worker(&sock_path, timeout) {
            Ok(stream) => stream,
            Err(error) => {
                crate::logln!("daemon: connect to {account} wedged ({error}), killing the worker");
                self.kill_process(account);
                // Only a socket nobody listens on is removed: a worker the
                // daemon does not track yet (restore) and could not kill
                // would be orphaned, logged in and unreachable.
                if error.text().contains("refused") || error.text().contains("no socket") {
                    let _ = std::fs::remove_file(&sock_path);
                }
                let text = format!("session unreachable for {account}: {error}");
                return Err(match error {
                    CallError::TimedOut(_) => CallError::TimedOut(text),
                    _ => CallError::Unreachable(text),
                });
            }
        };
        stream.set_read_timeout(Some(timeout)).map_err(|e| CallError::Protocol(e.to_string()))?;
        stream.set_write_timeout(Some(timeout)).map_err(|e| CallError::Protocol(e.to_string()))?;
        let mut buf = json::stringify(request);
        buf.push('\n');
        (&stream).write_all(buf.as_bytes()).map_err(|e| CallError::Protocol(e.to_string()))?;
        let mut line = String::new();
        BufReader::new(&stream).read_line(&mut line).map_err(|error| {
            if error.kind() == std::io::ErrorKind::WouldBlock {
                CallError::TimedOut(format!("worker for {account} did not answer in time (busy script or wedged session)"))
            } else {
                CallError::Protocol(error.to_string())
            }
        })?;
        if line.trim().is_empty() {
            return Ok(object(vec![]));
        }
        json::parse(&line).map_err(|e| CallError::Protocol(e.to_string()))
    }
}
/// Live worker binary behind a `current_exe()` path: after `cargo build`
/// replaces the file, "/proc/self/exe" reads "... (deleted)", so strip
/// that marker. `None` means the path is really gone (no guessing).
pub fn live_binary(exe: &std::path::Path) -> Option<std::path::PathBuf> {
    let rendered = exe.to_string_lossy();
    let live = rendered.strip_suffix(" (deleted)").unwrap_or(&rendered);
    let candidate = std::path::PathBuf::from(live);
    candidate.is_file().then(|| candidate)
}

/// Packet-trace line from `connection.rs` pktlog (`C>S ...` / `S>C ...`,
/// stderr, off unless the file flag or env enables it). Spectate and
/// `logs` drop these; the session log file keeps them for debug.
pub(crate) fn is_pktlog_line(line: &str) -> bool {
    line.starts_with("C>S ") || line.starts_with("S>C ")
}

/// Last lines of a (possibly huge) log without reading it whole.
pub(crate) fn tail_lines(path: &std::path::Path, lines: usize) -> Vec<String> {
    const WINDOW: u64 = 131072;
    use std::io::{Read, Seek};
    let mut handle = match std::fs::File::open(path) {
        Ok(handle) => handle,
        Err(_) => return Vec::new(),
    };
    let size = handle.seek(std::io::SeekFrom::End(0)).unwrap_or(0);
    let offset = size.saturating_sub(std::cmp::max(WINDOW, lines as u64 * 2048));
    if handle.seek(std::io::SeekFrom::Start(offset)).is_err() {
        return Vec::new();
    }
    let mut data = Vec::new();
    if handle.read_to_end(&mut data).is_err() {
        return Vec::new();
    }
    let mut found: Vec<String> = String::from_utf8_lossy(&data).split('\n').map(str::to_string).collect();
    if offset > 0 && !found.is_empty() {
        found.remove(0);
    }
    if lines == 0 {
        return Vec::new();
    }
    // A trailing newline leaves a final empty element: drop it.
    if found.last().is_some_and(|line| line.is_empty()) {
        found.pop();
    }
    if found.len() > lines {
        found[found.len() - lines..].to_vec()
    } else {
        found
    }
}

#[cfg(test)]
mod tests {
    use super::{connect_worker, is_pktlog_line, live_binary};
    use std::time::Duration;

    #[test]
    fn live_binary_strips_deleted_marker() {
        let dir = std::env::temp_dir().join(format!("lifescape-spawn-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let real = dir.join("orchestrator");
        std::fs::write(&real, b"fake").unwrap();
        assert_eq!(live_binary(&real), Some(real.clone()));
        let deleted = std::path::PathBuf::from(format!("{} (deleted)", real.display()));
        assert_eq!(live_binary(&deleted), Some(real.clone()));
        assert_eq!(live_binary(&dir.join("absent")), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn spectate_drops_pktlog_keeps_game() {
        assert!(is_pktlog_line("C>S OPNPC2 id=233 len=2 head=0316 w=1.0 pid=1"));
        assert!(is_pktlog_line("S>C NPC_INFO op=197 len=12 head=1b29 w=1.0 pid=1"));
        assert!(is_pktlog_line("C>S NO_TIMEOUT id=0 len=0 head= w=1.0 pid=1"));
        assert!(!is_pktlog_line("[09:15:22] [t=4264 Lumbridge] INFO act op_npc2 goblin slot=790"));
        assert!(!is_pktlog_line("[09:15:23] [t=3818 Lumbridge] INFO msg I can't reach that!"));
        assert!(!is_pktlog_line("[09:15:20] [t=? ?] INFO session === session run t01 woodcut ==="));
        assert!(!is_pktlog_line(""));
        // A line merely mentioning the marker mid-text is game content.
        assert!(!is_pktlog_line("say C>S hello"));
    }

    /// E14: a missing socket fails without spawning the helper thread
    /// (a dead worker needs no connexion attempt). Fast and typed,
    /// never a 30 s connect wait.
    #[test]
    fn missing_socket_spawns_no_thread() {
        let missing = std::env::temp_dir().join(format!("lifescape-no-such-sock-{}.sock", std::process::id()));
        let _ = std::fs::remove_file(&missing);
        let before = crate::bounded_call::spawned();
        let start = std::time::Instant::now();
        let error = connect_worker(&missing, Duration::from_secs(30)).expect_err("missing socket refuses");
        assert!(error.is_unreachable() && error.text().contains("session unreachable"), "typed, got {error}");
        assert!(start.elapsed() < Duration::from_secs(5), "no thread, no connect wait");
        assert_eq!(crate::bounded_call::spawned(), before, "no helper thread for a doomed connect");
    }
}

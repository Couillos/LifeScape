//! One line format for the per-bot log (`run/logs/<account>.log`).
//!
//! `[HH:MM:SS] [t=<tick> <zone>] <LEVEL> <source> <text>`: UTC wall clock,
//! the game tick and zone (`?` when unknown), a level and a source on
//! every line. Every writer (SDK bot, session, scripts) goes through
//! `format_line`; positions go through `pos` / `pos_lxz`.

/// Severity of a log line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Info,
    Warn,
    Block,
    Err,
}

impl Level {
    pub fn as_str(self) -> &'static str {
        match self {
            Level::Info => "INFO",
            Level::Warn => "WARN",
            Level::Block => "BLOCK",
            Level::Err => "ERR",
        }
    }
}

/// Who wrote a log line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Act,
    Nav,
    Msg,
    Script,
    Session,
    Report,
    Market,
    Brain,
}

impl Source {
    pub fn as_str(self) -> &'static str {
        match self {
            Source::Act => "act",
            Source::Nav => "nav",
            Source::Msg => "msg",
            Source::Script => "script",
            Source::Session => "session",
            Source::Report => "report",
            Source::Market => "market",
            Source::Brain => "brain",
        }
    }
}

/// `HH:MM:SS` (UTC) of a unix second count.
pub fn clock_of(secs: u64) -> String {
    format!("{:02}:{:02}:{:02}", (secs / 3600) % 24, (secs / 60) % 60, secs % 60)
}

/// `HH:MM:SS` (UTC) now.
pub fn clock_now() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|span| span.as_secs()).unwrap_or(0);
    clock_of(secs)
}

/// The single line formatter. `tick` / `zone` are `None` when unknown.
pub fn format_line(clock: &str, tick: Option<u64>, zone: &str, level: Level, source: Source, text: &str) -> String {
    let tick_text = tick.map(|tick| tick.to_string()).unwrap_or_else(|| "?".to_string());
    let zone = if zone.is_empty() { "?" } else { zone };
    format!("[{clock}] [t={tick_text} {zone}] {} {} {text}", level.as_str(), source.as_str())
}

/// Receiver of formatted log lines (the session's buffered sink).
pub type LineSink = std::sync::Arc<dyn Fn(&str) + Send + Sync>;

/// Owned snapshot of a bot's log stamp (tick, zone, position, sink): lets
/// code emit a line while it still needs the bot mutably in the same
/// expression (`Bot::log_ctx`).
#[derive(Clone)]
pub struct LogCtx {
    pub tick: u64,
    pub zone: String,
    /// SDK order `(level, x, z)`.
    pub position: (i32, i32, i32),
    sink: Option<LineSink>,
}

impl LogCtx {
    pub fn new(tick: u64, zone: &str, position: (i32, i32, i32), sink: Option<LineSink>) -> Self {
        LogCtx { tick, zone: zone.to_string(), position, sink }
    }

    /// Emit one line: to the sink, else to stdout.
    pub fn emit(&self, level: Level, source: Source, text: &str) {
        emit_line(&self.sink, Some(self.tick), &self.zone, level, source, text);
    }
}

/// Format and deliver one line (the only stdout fallback of the SDK).
pub fn emit_line(sink: &Option<LineSink>, tick: Option<u64>, zone: &str, level: Level, source: Source, text: &str) {
    // One stamped line per `\n`-separated chunk.
    for chunk in text.split('\n').filter(|chunk| !chunk.is_empty()) {
        let line = format_line(&clock_now(), tick, zone, level, source, chunk);
        match sink {
            Some(sink) => sink(&line),
            None => println!("{line}"),
        }
    }
}

/// Position in the one log spelling: `(x,z,level)`.
pub fn pos(x: i32, z: i32, level: i32) -> String {
    format!("({x},{z},{level})")
}

/// Same from the SDK's `(level, x, z)` tuple (`Bot::position()`).
pub fn pos_lxz(position: (i32, i32, i32)) -> String {
    pos(position.1, position.2, position.0)
}

/// An optional `(x, z, level)` site in the common spelling, `none` when absent.
pub fn site(site: Option<(i32, i32, i32)>) -> String {
    site.map_or_else(|| "none".to_string(), |(x, z, level)| pos(x, z, level))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn golden_lines() {
        assert_eq!(
            format_line("09:15:22", Some(129837), "Market", Level::Info, Source::Act, "walk_to (3087,3228,0) timeout=40"),
            "[09:15:22] [t=129837 Market] INFO act walk_to (3087,3228,0) timeout=40"
        );
        assert_eq!(
            format_line("00:00:01", None, "", Level::Err, Source::Session, "panic at a.rs:1: boom"),
            "[00:00:01] [t=? ?] ERR session panic at a.rs:1: boom"
        );
        assert_eq!(
            format_line("23:59:59", Some(7), "Lumbridge", Level::Block, Source::Session, "x"),
            "[23:59:59] [t=7 Lumbridge] BLOCK session x"
        );
        assert_eq!(format_line("01:02:03", Some(1), "?", Level::Warn, Source::Nav, "t"), "[01:02:03] [t=1 ?] WARN nav t");
    }

    #[test]
    fn every_level_and_source_renders() {
        let levels = [Level::Info, Level::Warn, Level::Block, Level::Err].map(Level::as_str);
        assert_eq!(levels, ["INFO", "WARN", "BLOCK", "ERR"]);
        let sources = [Source::Act, Source::Nav, Source::Msg, Source::Script, Source::Session, Source::Report, Source::Market, Source::Brain].map(Source::as_str);
        assert_eq!(sources, ["act", "nav", "msg", "script", "session", "report", "market", "brain"]);
    }

    #[test]
    fn multi_line_text_gives_one_stamped_line_per_chunk() {
        use std::sync::{Arc, Mutex};
        let seen = Arc::new(Mutex::new(Vec::<String>::new()));
        let inner = Arc::clone(&seen);
        let sink: Option<LineSink> = Some(Arc::new(move |line: &str| inner.lock().unwrap().push(line.to_string())));
        emit_line(&sink, Some(3), "Z", Level::Info, Source::Script, "a\nb\n\nc");
        let lines = seen.lock().unwrap().clone();
        assert_eq!(lines.len(), 3);
        assert!(lines[1].ends_with("[t=3 Z] INFO script b"));
    }

    #[test]
    fn clock_wraps_at_a_day() {
        assert_eq!(clock_of(86_400 + 3_661), "01:01:01");
    }

    #[test]
    fn positions_use_one_spelling() {
        assert_eq!(pos(3087, 3228, 0), "(3087,3228,0)");
        assert_eq!(pos_lxz((0, 3088, 3247)), "(3088,3247,0)");
    }
}

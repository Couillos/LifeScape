#![forbid(unsafe_code)]
//! Brain incidents, typed (errors lot 3): a node abandoned, a graph or a
//! goal stuck, a skill banned, a revive cap, a window without progress, an
//! idle or stranded bot. The brain used to write a sentence with `logln!`
//! and the errors collector re-discovered it by substring matching, so
//! rewording a sentence silently dropped the incident from the errors
//! page. Now the brain builds a `BrainIncident` and calls `report`, which
//! (a) writes the daemon log line (the exact text of the sentence, same as
//! before: `run/orchestrator.log`, `tools/baseline.py` and the idle reasons
//! read it), (b) hands the typed incident to the collector's sink, (c)
//! hands it to the bot-note sink that forwards one line to the account's
//! own log. The daemon registers both sinks at startup (like `log_sink`);
//! the core cannot name the daemon or the brain.

use std::sync::OnceLock;

/// What happened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IncidentKind {
    Abandoned,
    GraphStuck,
    GoalStuck,
    NoProgress,
    IdleBot,
    Stranded,
    ReviveCap,
    SkillBanned,
}

impl IncidentKind {
    /// The `kind` of the error row (stable: groups and filters key on it).
    pub fn row_kind(self) -> &'static str {
        match self {
            IncidentKind::Abandoned => "abandoned",
            IncidentKind::GraphStuck => "graph_stuck",
            IncidentKind::GoalStuck => "goal_stuck",
            IncidentKind::NoProgress => "no_progress",
            IncidentKind::IdleBot => "idle_bot",
            IncidentKind::Stranded => "stranded",
            IncidentKind::ReviveCap => "revive_cap",
            IncidentKind::SkillBanned => "skill_banned",
        }
    }

    /// Level of the note in the bot's own log (`WARN` or `ERR`).
    pub fn note_level(self) -> &'static str {
        match self {
            IncidentKind::Abandoned | IncidentKind::NoProgress | IncidentKind::SkillBanned | IncidentKind::IdleBot => "WARN",
            IncidentKind::GraphStuck | IncidentKind::GoalStuck | IncidentKind::Stranded | IncidentKind::ReviveCap => "ERR",
        }
    }
}

/// One brain incident. `text` is the human sentence (the daemon line minus
/// its `brain <account>: ` prefix); the other fields are what the errors
/// row groups on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrainIncident {
    pub account: String,
    pub kind: IncidentKind,
    /// Node id (`n36`) for an abandon or a window without progress.
    pub node: Option<String>,
    /// The banned skill.
    pub script: Option<String>,
    /// The cause the row's signature is built from (the abandon error, the
    /// ban cause, the no-progress reason, the idle reasons).
    pub cause: String,
    pub text: String,
}

impl BrainIncident {
    fn new(account: &str, kind: IncidentKind, cause: String, text: String) -> Self {
        BrainIncident { account: account.to_string(), kind, node: None, script: None, cause, text }
    }

    /// `nX <outcome> -> abandoned (failures a/b blocks c) <error>`; an empty
    /// error falls back on the outcome. `detail` is the text in parentheses.
    pub fn abandoned(account: &str, node: &str, outcome: &str, detail: &str, error: &str) -> Self {
        let cause = if error.is_empty() { outcome } else { error };
        let mut incident = Self::new(account, IncidentKind::Abandoned, cause.to_string(), format!("{node} {outcome} -> abandoned ({detail}) {error}"));
        incident.node = Some(node.to_string());
        incident
    }

    pub fn graph_stuck(account: &str, summary: &str) -> Self {
        Self::new(account, IncidentKind::GraphStuck, summary.to_string(), format!("graph stuck, nothing left to run; abandoned: {summary}"))
    }

    pub fn goal_stuck(account: &str, goal: &str, cause: &str) -> Self {
        Self::new(account, IncidentKind::GoalStuck, cause.to_string(), format!("goal {goal} stuck: {cause}"))
    }

    /// `goal stuck -> next goal <label>`: a stuck goal closed and the next
    /// one drawn (the cause is in the line before).
    pub fn goal_stuck_next(account: &str, label: &str) -> Self {
        let text = format!("goal stuck -> next goal {label}");
        Self::new(account, IncidentKind::GoalStuck, text.clone(), text)
    }

    /// `nX no progress: <reason>`.
    pub fn no_progress(account: &str, node: &str, reason: &str) -> Self {
        let mut incident = Self::new(account, IncidentKind::NoProgress, reason.to_string(), format!("{node} no progress: {reason}"));
        incident.node = Some(node.to_string());
        incident
    }

    /// `idle <N>s without a script: <reasons>`.
    pub fn idle_bot(account: &str, idle_secs: u64, reasons: &str) -> Self {
        Self::new(account, IncidentKind::IdleBot, reasons.to_string(), format!("idle {idle_secs}{}{reasons}", crate::log_markers::ALERT_MARKER))
    }

    /// `stranded at (x,z,level): <detail>`.
    pub fn stranded(account: &str, tile: (i64, i64, i64), detail: &str) -> Self {
        let text = format!("{}({},{},{}): {detail}", crate::log_markers::STRANDED_MARKER, tile.0, tile.1, tile.2);
        Self::new(account, IncidentKind::Stranded, detail.to_string(), text)
    }

    pub fn revive_cap(account: &str, max_revives: usize) -> Self {
        let text = format!("revive cap reached ({max_revives} per node), standing by (operator decides)");
        Self::new(account, IncidentKind::ReviveCap, text.clone(), text)
    }

    /// `skill <s> banned <ticks> ticks: <class> (node <n>, <last error>)`.
    pub fn skill_banned(account: &str, skill: &str, ticks: i64, class: &str, node: &str, last_error: &str) -> Self {
        let cause = format!("{class} (node {node}, {last_error})");
        let mut incident = Self::new(account, IncidentKind::SkillBanned, cause.clone(), format!("skill {skill} banned {ticks} ticks: {cause}"));
        incident.script = Some(skill.to_string());
        incident.node = Some(node.to_string());
        incident
    }

    /// The daemon log line, as the brain always wrote it.
    pub fn line(&self) -> String {
        format!("brain {}: {}", self.account, self.text)
    }
}

type Sink = fn(&BrainIncident);

static COLLECTOR: OnceLock<Sink> = OnceLock::new();
static NOTE: OnceLock<Sink> = OnceLock::new();

/// Register the errors collector's sink (first registration wins).
pub fn register_sink(sink: Sink) {
    let _ = COLLECTOR.set(sink);
}

/// Register the sink forwarding a note to the account's worker (first
/// registration wins). It must never block the caller (the brain thread).
pub fn register_note_sink(sink: Sink) {
    let _ = NOTE.set(sink);
}

/// Report one incident: the daemon log line (unchanged text), then the
/// collector and the bot note. Both sinks are no-ops until registered.
pub fn report(incident: BrainIncident) {
    crate::logln!("{}", incident.line());
    if let Some(sink) = COLLECTOR.get() {
        sink(&incident);
    }
    if let Some(sink) = NOTE.get() {
        sink(&incident);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The sentences the brain wrote before the type existed, kind by kind.
    #[test]
    fn each_incident_writes_todays_daemon_line() {
        let cases: Vec<(BrainIncident, &str)> = vec![
            (
                BrainIncident::abandoned("t01", "n7", "Failure(\"x\")", "failures 3/3 blocks 0", "Blocked: no axe"),
                "brain t01: n7 Failure(\"x\") -> abandoned (failures 3/3 blocks 0) Blocked: no axe",
            ),
            (BrainIncident::graph_stuck("t01", "2 nodes (0 by cascade); roots: n1"), "brain t01: graph stuck, nothing left to run; abandoned: 2 nodes (0 by cascade); roots: n1"),
            (BrainIncident::goal_stuck("t01", "reach woodcutting 40", "no axe"), "brain t01: goal reach woodcutting 40 stuck: no axe"),
            (BrainIncident::no_progress("t01", "n9", "3 budget windows in a row"), "brain t01: n9 no progress: 3 budget windows in a row"),
            (BrainIncident::idle_bot("t01", 300, "a | b"), "brain t01: idle 300s without a script: a | b"),
            (
                BrainIncident::stranded("t01", (3032, 3214, 1), "no route leaves this tile"),
                "brain t01: stranded at (3032,3214,1): no route leaves this tile",
            ),
            (BrainIncident::revive_cap("t01", 3), "brain t01: revive cap reached (3 per node), standing by (operator decides)"),
            (
                BrainIncident::skill_banned("t01", "mining", 6000, "failure", "n4", "no pickaxe"),
                "brain t01: skill mining banned 6000 ticks: failure (node n4, no pickaxe)",
            ),
        ];
        for (incident, line) in cases {
            assert_eq!(incident.line(), line);
        }
    }

    #[test]
    fn levels_split_warnings_from_errors() {
        use IncidentKind::*;
        for kind in [Abandoned, NoProgress, SkillBanned, IdleBot] {
            assert_eq!(kind.note_level(), "WARN");
        }
        for kind in [GraphStuck, GoalStuck, Stranded, ReviveCap] {
            assert_eq!(kind.note_level(), "ERR");
        }
    }
}

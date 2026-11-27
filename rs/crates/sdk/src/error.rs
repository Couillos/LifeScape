//! Typed SDK errors with position/target/state context.
//!
//! Every failure carries where the bot stood, what it wanted, and what it
//! saw, so a script (or a log reader) never has to guess. No silent
//! fallbacks: errors propagate to the caller.

/// Typed failure for every SDK operation.
#[derive(Debug, Clone)]
pub enum Error {
    /// Socket or file failure: what was attempted and where.
    Io(String),
    /// Login refused by the server (bad credentials, stale session...).
    Login(String),
    /// Unknown opcode or malformed frame: includes the raw bytes seen.
    Protocol(String),
    /// No reachable tile, door, target or portal for the request.
    Unreachable(String),
    /// The SDK cannot read or expose player state (bad table, bad write).
    State(String),
    /// A tick-bounded wait ran out: includes position, target and ticks.
    Timeout(String),
    /// The bot kept moving for the whole settle bound before a plan
    /// (`wait_until_still`): no plan was drawn. Not a dead stand, not a
    /// stalled leg, not an impossible route.
    NeverStill(String),
    /// Operator asked the run to stop (unload/close): unwinds the script
    /// to the next pump instead of finishing the current action.
    Interrupted(String),
    /// The planner found no route: carries the diagnosis (reason, closest
    /// reachable tile, missing requirements, nearby disabled transitions).
    Travel(String),
    /// A walk leg made no progress for the stall bound: carries the leg,
    /// the suspect tile and the last game message.
    StepRefused(String),
    /// A planned door never opened (or its crossing step failed): carries
    /// the door, the position and the last game message.
    DoorDidNotOpen(String),
    /// A transition ride never moved the bot: carries the transition,
    /// the stand and the last game message.
    RideDidNotMove(String),
    /// A transition ride landed somewhere unexpected: carries expected
    /// versus observed position.
    RideWrongDestination(String),
    /// A required tool, input, food or access is missing and cannot be
    /// conjured on the spot: carries what is missing. The brain turns it
    /// into a sub-task; scripts never work around it silently.
    Blocked { missing: Vec<String> },
    /// A choice dialogue opened mid-ride: carries the prompt and options.
    /// The executor never picks; the caller (or prober data) decides.
    NeedsDialogueChoice(String),
    /// Final navigation failure with its replay dossier (§6.4): the kind,
    /// the failing segment, where the bot stood, what was wanted versus
    /// seen, and the dossier path when one was written.
    TravelFailure(TravelError),
}

/// Final navigation failure kind (§6.4): one per executor outcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TravelErrorKind {
    NoRoute,
    StepRefused,
    DoorDidNotOpen,
    RideDidNotMove,
    RideWrongDestination,
    NeedsDialogueChoice,
    Timeout,
    NeverStill,
    Interrupted,
    Io,
}

impl TravelErrorKind {
    pub fn as_str(self) -> &'static str {
        match self {
            TravelErrorKind::NoRoute => "NoRoute",
            TravelErrorKind::StepRefused => "StepRefused",
            TravelErrorKind::DoorDidNotOpen => "DoorDidNotOpen",
            TravelErrorKind::RideDidNotMove => "RideDidNotMove",
            TravelErrorKind::RideWrongDestination => "RideWrongDestination",
            TravelErrorKind::NeedsDialogueChoice => "NeedsDialogueChoice",
            TravelErrorKind::Timeout => "Timeout",
            TravelErrorKind::NeverStill => "NeverStill",
            TravelErrorKind::Interrupted => "Interrupted",
            TravelErrorKind::Io => "Io",
        }
    }

    /// Executor classification of a terminal error. Plan-side failures
    /// (custom edge with no live executor, unreachable, state) file under
    /// NoRoute: the plan asked for something unexecutable.
    pub fn of(error: &Error) -> TravelErrorKind {
        match error {
            Error::StepRefused(_) => TravelErrorKind::StepRefused,
            Error::DoorDidNotOpen(_) => TravelErrorKind::DoorDidNotOpen,
            Error::RideDidNotMove(_) => TravelErrorKind::RideDidNotMove,
            Error::RideWrongDestination(_) => TravelErrorKind::RideWrongDestination,
            Error::NeedsDialogueChoice(_) => TravelErrorKind::NeedsDialogueChoice,
            Error::Timeout(_) => TravelErrorKind::Timeout,
            Error::NeverStill(_) => TravelErrorKind::NeverStill,
            Error::Interrupted(_) => TravelErrorKind::Interrupted,
            Error::Io(_) | Error::Login(_) => TravelErrorKind::Io,
            _ => TravelErrorKind::NoRoute,
        }
    }
}

/// One failed `travel_to`: what broke, where, and the replay dossier.
#[derive(Debug, Clone)]
pub struct TravelError {
    pub kind: TravelErrorKind,
    pub segment_index: Option<usize>,
    /// (x, z, level): explicit order, unlike `World::position`.
    pub position: (i32, i32, i32),
    pub tick: u64,
    pub expected: String,
    pub observed: String,
    pub dossier: Option<std::path::PathBuf>,
    /// Requirement tags a NoRoute diagnosis found missing (`coins:60` for
    /// the Karamja boat): the caller may fetch them and walk again.
    pub missing: Vec<String>,
}

impl Error {
    /// Coins a travel failure lacks in the pack for a fare (`coins:N`
    /// requirement of a NoRoute), if that is what blocked it.
    pub fn missing_coins(&self) -> Option<u32> {
        let Error::TravelFailure(failure) = self else { return None };
        failure.missing.iter().filter_map(|tag| tag.strip_prefix("coins:")?.parse::<u32>().ok()).max()
    }
}

impl Error {
    /// Stable kind word: the variant name; a `TravelFailure` reports its
    /// travel kind (`NoRoute`, `StepRefused`...). The errors page groups by it.
    pub fn kind(&self) -> &'static str {
        match self {
            Error::Io(_) => "Io",
            Error::Login(_) => "Login",
            Error::Protocol(_) => "Protocol",
            Error::Unreachable(_) => "Unreachable",
            Error::State(_) => "State",
            Error::Timeout(_) => "Timeout",
            Error::NeverStill(_) => "NeverStill",
            Error::Interrupted(_) => "Interrupted",
            Error::Travel(_) => "Travel",
            Error::StepRefused(_) => "StepRefused",
            Error::DoorDidNotOpen(_) => "DoorDidNotOpen",
            Error::RideDidNotMove(_) => "RideDidNotMove",
            Error::RideWrongDestination(_) => "RideWrongDestination",
            Error::NeedsDialogueChoice(_) => "NeedsDialogueChoice",
            Error::Blocked { .. } => "Blocked",
            Error::TravelFailure(failure) => failure.kind.as_str(),
        }
    }

    /// The word `Display` writes before the detail.
    fn prefix(&self) -> &'static str {
        match self {
            Error::Io(_) => "io",
            Error::Login(_) => "login",
            Error::Protocol(_) => "protocol",
            Error::Unreachable(_) => "unreachable",
            Error::State(_) => "state",
            Error::Timeout(_) => "timeout",
            Error::NeverStill(_) => "never still",
            Error::Interrupted(_) => "interrupted",
            Error::Travel(_) => "travel",
            Error::StepRefused(_) => "step refused",
            Error::DoorDidNotOpen(_) => "door did not open",
            Error::RideDidNotMove(_) => "ride did not move",
            Error::RideWrongDestination(_) => "ride wrong destination",
            Error::NeedsDialogueChoice(_) => "needs dialogue choice",
            Error::Blocked { .. } => "blocked, missing",
            Error::TravelFailure(_) => "travel failure",
        }
    }

    /// The text without the type prefix (`Display` is `<prefix>: <detail>`,
    /// except a travel failure, which reads `travel failure <detail>` with
    /// its travel kind first in the detail).
    pub fn detail(&self) -> String {
        match self {
            Error::Io(text)
            | Error::Login(text)
            | Error::Protocol(text)
            | Error::Unreachable(text)
            | Error::State(text)
            | Error::Timeout(text)
            | Error::NeverStill(text)
            | Error::Interrupted(text)
            | Error::Travel(text)
            | Error::StepRefused(text)
            | Error::DoorDidNotOpen(text)
            | Error::RideDidNotMove(text)
            | Error::RideWrongDestination(text)
            | Error::NeedsDialogueChoice(text) => text.clone(),
            Error::Blocked { missing } => missing.join(", "),
            Error::TravelFailure(failure) => format!(
                "{} seg={:?} at {} t={} expected={} observed={} dossier={:?}",
                failure.kind.as_str(),
                failure.segment_index,
                crate::logline::pos(failure.position.0, failure.position.1, failure.position.2),
                failure.tick,
                failure.expected,
                failure.observed,
                failure.dossier,
            ),
        }
    }

    /// The text to embed as the cause inside another error of kind
    /// `outer`: the bare detail when it is the same kind (so no
    /// `step refused: ...; step refused: ...`), else the full display.
    pub fn cause_text(&self, outer: &str) -> String {
        if self.kind() == outer { self.detail() } else { self.to_string() }
    }

    /// Replay dossier path of a travel failure, when one was written.
    pub fn dossier_path(&self) -> Option<&std::path::Path> {
        match self {
            Error::TravelFailure(failure) => failure.dossier.as_deref(),
            _ => None,
        }
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::TravelFailure(_) => write!(formatter, "{} {}", self.prefix(), self.detail()),
            _ => write!(formatter, "{}: {}", self.prefix(), self.detail()),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(err: std::io::Error) -> Error {
        Error::Io(err.to_string())
    }
}

impl From<crate::buffer::ReadError> for Error {
    fn from(err: crate::buffer::ReadError) -> Error {
        Error::Protocol(err.to_string())
    }
}

pub type Result<T> = std::result::Result<T, Error>;

/// True for a cooperative stop: retry loops must propagate it instead of
/// converting it into Unreachable/Timeout and walking on.
pub fn is_interrupted(error: &Error) -> bool {
    matches!(error, Error::Interrupted(_))
}

/// True for a missing requirement: the brain turns it into a sub-task
/// instead of retrying the same action.
pub fn is_blocked(error: &Error) -> bool {
    matches!(error, Error::Blocked { .. })
}

#[cfg(test)]
mod kind_tests {
    use super::*;

    fn failure(kind: TravelErrorKind) -> Error {
        Error::TravelFailure(TravelError {
            kind,
            segment_index: Some(2),
            position: (3200, 3210, 0),
            tick: 9,
            expected: "e".to_string(),
            observed: "o".to_string(),
            dossier: Some(std::path::PathBuf::from("run/failures/a-9.json")),
            missing: Vec::new(),
        })
    }

    #[test]
    fn each_variant_reports_its_own_kind_and_a_single_prefix() {
        let cases: Vec<(Error, &str, &str)> = vec![
            (Error::Io("x".into()), "Io", "io: x"),
            (Error::Login("x".into()), "Login", "login: x"),
            (Error::Protocol("x".into()), "Protocol", "protocol: x"),
            (Error::Unreachable("x".into()), "Unreachable", "unreachable: x"),
            (Error::State("x".into()), "State", "state: x"),
            (Error::Timeout("x".into()), "Timeout", "timeout: x"),
            (Error::NeverStill("x".into()), "NeverStill", "never still: x"),
            (Error::Interrupted("x".into()), "Interrupted", "interrupted: x"),
            (Error::Travel("x".into()), "Travel", "travel: x"),
            (Error::StepRefused("x".into()), "StepRefused", "step refused: x"),
            (Error::DoorDidNotOpen("x".into()), "DoorDidNotOpen", "door did not open: x"),
            (Error::RideDidNotMove("x".into()), "RideDidNotMove", "ride did not move: x"),
            (Error::RideWrongDestination("x".into()), "RideWrongDestination", "ride wrong destination: x"),
            (Error::NeedsDialogueChoice("x".into()), "NeedsDialogueChoice", "needs dialogue choice: x"),
        ];
        for (error, kind, display) in cases {
            assert_eq!(error.kind(), kind);
            assert_eq!(error.detail(), "x");
            assert_eq!(error.to_string(), display);
        }
        let blocked = Error::Blocked { missing: vec!["axe".into(), "coins:5".into()] };
        assert_eq!((blocked.kind(), blocked.detail().as_str()), ("Blocked", "axe, coins:5"));
        assert_eq!(blocked.to_string(), "blocked, missing: axe, coins:5");
    }

    #[test]
    fn a_travel_failure_reports_its_travel_kind() {
        let error = failure(TravelErrorKind::NoRoute);
        assert_eq!(error.kind(), "NoRoute");
        assert!(error.detail().starts_with("NoRoute seg=Some(2) at (3200,3210,0) t=9"));
        assert!(error.to_string().starts_with("travel failure NoRoute seg="));
        assert_eq!(error.dossier_path().and_then(|path| path.to_str()), Some("run/failures/a-9.json"));
        assert_eq!(failure(TravelErrorKind::StepRefused).kind(), "StepRefused");
        assert!(Error::Io("x".into()).dossier_path().is_none());
    }

    #[test]
    fn a_nested_cause_of_the_same_kind_drops_its_prefix() {
        let inner = Error::StepRefused("wanted (1,2,0)".into());
        assert_eq!(inner.cause_text("StepRefused"), "wanted (1,2,0)");
        assert_eq!(inner.cause_text("Timeout"), "step refused: wanted (1,2,0)");
    }
}

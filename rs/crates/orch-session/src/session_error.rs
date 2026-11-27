//! One error report: the object every failed run leaves in `last_error`
//! and in the task report, and the typed fields of the `script_error`
//! event frame. Built once from the typed `ScriptError`, never re-guessed
//! from its text.

use lifescape_json::{object, str_value, Value};
use lifescape_scripts::ScriptError;

/// Where, what and when of a failed run. `message` is the display text
/// (one type prefix, what the brain and the log read); `detail` is the
/// same without the prefix.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ErrorReport {
    pub where_: String,
    /// Coarse type: `Sdk`, `Usage`, `Failed`, `Blocked`, `exit`.
    pub type_: String,
    /// Fine kind: the SDK kind (`NoRoute`, `Timeout`...) or the type.
    pub kind: String,
    pub message: String,
    pub detail: String,
    /// `(level, x, z)`, the SDK's `Bot::position()` order.
    pub at: (i32, i32, i32),
    pub tick: u64,
    /// Travel dossier path, when the SDK wrote one.
    pub dossier: Option<String>,
}

impl ErrorReport {
    pub fn from_script(script: &str, error: &ScriptError, at: (i32, i32, i32), tick: u64) -> ErrorReport {
        ErrorReport {
            where_: script.to_string(),
            type_: error.type_name().to_string(),
            kind: error.kind().to_string(),
            message: error.to_string(),
            detail: error.detail(),
            at,
            tick,
            dossier: error.dossier(),
        }
    }

    /// A script that returned a non-zero exit code.
    pub fn exit(script: &str, code: i32, at: (i32, i32, i32), tick: u64) -> ErrorReport {
        let message = format!("run returned {code}");
        ErrorReport { where_: script.to_string(), type_: "exit".to_string(), kind: "exit".to_string(), detail: message.clone(), message, at, tick, dossier: None }
    }

    /// The JSON object: `at` stays `[level, x, z]` (collector, brain, front).
    pub fn to_value(&self) -> Value {
        let (level, pos_x, pos_z) = self.at;
        let mut fields = vec![
            ("where", str_value(&self.where_)),
            ("type", str_value(&self.type_)),
            ("kind", str_value(&self.kind)),
            ("message", str_value(&self.message)),
            ("detail", str_value(&self.detail)),
            ("at", Value::Arr(vec![Value::Int(i64::from(level)), Value::Int(i64::from(pos_x)), Value::Int(i64::from(pos_z))])),
            ("tick", Value::Int(self.tick as i64)),
        ];
        if let Some(dossier) = &self.dossier {
            fields.push(("dossier", str_value(dossier)));
        }
        object(fields)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lifescape_sdk::error::Error;

    #[test]
    fn an_sdk_error_keeps_its_own_kind_in_the_object() {
        let error = ScriptError::Sdk(Error::StepRefused("wanted (1,2,0)".into()));
        let value = ErrorReport::from_script("woodcut", &error, (0, 3200, 3210), 77).to_value();
        assert_eq!(value.get("where").as_str(), Some("woodcut"));
        assert_eq!(value.get("type").as_str(), Some("Sdk"));
        assert_eq!(value.get("kind").as_str(), Some("StepRefused"));
        assert_eq!(value.get("message").as_str(), Some("step refused: wanted (1,2,0)"));
        assert_eq!(value.get("detail").as_str(), Some("wanted (1,2,0)"));
        assert_eq!(value.get("at").as_arr().map(Vec::len), Some(3));
        assert_eq!(value.get("tick").as_i64(), Some(77));
    }

    #[test]
    fn exit_and_blocked_use_the_same_object() {
        let exit = ErrorReport::exit("fish", 3, (1, 2, 3), 5).to_value();
        assert_eq!((exit.get("type").as_str(), exit.get("kind").as_str()), (Some("exit"), Some("exit")));
        assert_eq!(exit.get("message").as_str(), Some("run returned 3"));
        let blocked = ScriptError::Blocked { missing: vec!["axe".into()] };
        let value = ErrorReport::from_script("fish", &blocked, (0, 1, 2), 5).to_value();
        assert_eq!((value.get("type").as_str(), value.get("kind").as_str()), (Some("Blocked"), Some("Blocked")));
        assert_eq!(value.get("message").as_str(), Some("blocked, missing: axe"));
    }
}

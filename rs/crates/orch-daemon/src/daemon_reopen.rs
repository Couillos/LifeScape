#![forbid(unsafe_code)]
//! Automatic reopen of a disconnected bot (user 2026-11-28, "relance
//! automatique"). A worker that died, or whose game session dropped
//! (market unreachable at a daemon restart...), leaves its job
//! `Status::Disconnected`: the brain launch, the idle watch and the
//! frozen-session watchdog all skip it by design, so nothing ever woke it
//! again. This thread does: after a grace delay (the worker's own
//! reconnect logic gets its chance) it runs `redeploy_job` (close then
//! reopen under one lifecycle claim, with the login-hold retry), reports
//! each reopen as a typed `session / auto_reopen` error row, and parks the
//! job loudly after `REOPEN_MAX_ATTEMPTS` in `REOPEN_WINDOW_SECS`.
//!
//! An operator close never comes back here: `close_claimed` removes the
//! job from the registry, while a worker death or a dropped session keeps
//! it (status `Disconnected`). Paused and held jobs, and the staff
//! accounts (`economy_guard::excluded_accounts`), are left alone.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use lifescape_json::{object, str_value, Value};

use crate::daemon::Orchestrator;
use crate::job_state::Status;

/// Wall seconds a job stays `Disconnected` before the reopen fires.
pub const REOPEN_GRACE_SECS: f64 = 120.0;
/// Poison window and cap: this many automatic reopens inside the window
/// park the job for the operator.
pub const REOPEN_WINDOW_SECS: f64 = 1800.0;
pub const REOPEN_MAX_ATTEMPTS: usize = 3;
const SCAN_EVERY: Duration = Duration::from_secs(10);

/// Per-account memory of the reopen thread.
#[derive(Default)]
pub(crate) struct ReopenState {
    /// Wall time the job was first seen `Disconnected` (this stretch).
    since: Option<f64>,
    /// Wall times of the recent automatic reopens.
    attempts: Vec<f64>,
    /// The park was already reported.
    parked: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ReopenVerdict {
    /// Nothing to do (connected, paused, held, staff, operator closed).
    Leave,
    /// Disconnected, grace not elapsed.
    Wait,
    /// Reopen now.
    Reopen,
    /// Cap reached inside the window: park for the operator.
    Park,
}

/// Pure decision. `registered` is false once an operator close removed
/// the job: never reopened. Records `since` and prunes old attempts.
pub(crate) fn reopen_verdict(registered: bool, status: &Status, paused: bool, held: bool, staff: bool, state: &mut ReopenState, now: f64) -> ReopenVerdict {
    if !registered || *status != Status::Disconnected {
        state.since = None;
        state.parked = false;
        return ReopenVerdict::Leave;
    }
    if paused || held || staff {
        return ReopenVerdict::Leave;
    }
    let since = *state.since.get_or_insert(now);
    if now - since < REOPEN_GRACE_SECS {
        return ReopenVerdict::Wait;
    }
    state.attempts.retain(|at| now - at < REOPEN_WINDOW_SECS);
    if state.attempts.len() >= REOPEN_MAX_ATTEMPTS {
        return ReopenVerdict::Park;
    }
    ReopenVerdict::Reopen
}

/// Start the reopen thread once (daemon only).
pub fn start(orch: &Arc<Orchestrator>) {
    let weak = Arc::downgrade(orch);
    std::thread::Builder::new()
        .name("auto-reopen".to_string())
        .spawn(move || {
            let mut states: HashMap<String, ReopenState> = HashMap::new();
            loop {
                std::thread::sleep(SCAN_EVERY);
                let Some(orch) = weak.upgrade() else { return };
                if !orch.is_running_flag() {
                    continue;
                }
                orch.reopen_pass(&mut states);
            }
        })
        .expect("auto-reopen thread spawns");
}

impl Orchestrator {
    pub(crate) fn is_running_flag(&self) -> bool {
        self.running.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// One scan of the registry; reopens run here, off the supervisor.
    pub(crate) fn reopen_pass(self: &Arc<Self>, states: &mut HashMap<String, ReopenState>) {
        let staff = crate::economy_guard::excluded_accounts();
        let jobs: Vec<(String, Arc<crate::jobs::Job>)> = self.jobs.lock().unwrap().iter().map(|(name, job)| (name.clone(), job.clone())).collect();
        let now = crate::jobs::now_secs();
        states.retain(|name, _| jobs.iter().any(|(known, _)| known == name));
        for (account, job) in jobs {
            let (status, paused, held) = match job.inner.try_lock() {
                Ok(inner) => (inner.status.clone(), inner.paused, inner.held),
                Err(_) => continue,
            };
            let is_staff = staff.contains(&account.to_lowercase()) || matches!(account.to_lowercase().as_str(), "admin" | "admin2" | "bite");
            let state = states.entry(account.clone()).or_default();
            match reopen_verdict(true, &status, paused, held, is_staff, state, now) {
                ReopenVerdict::Leave | ReopenVerdict::Wait => {}
                ReopenVerdict::Park => {
                    if !state.parked {
                        state.parked = true;
                        let message = format!("auto reopen parked: {REOPEN_MAX_ATTEMPTS} reopens in {:.0} min did not hold, operator decides", REOPEN_WINDOW_SECS / 60.0);
                        crate::logln!("auto-reopen {account}: {message}");
                        if let Ok(mut inner) = job.inner.try_lock() {
                            inner.last_error = Some(object(vec![
                                ("where", str_value("auto_reopen")),
                                ("type", str_value("auto_reopen_parked")),
                                ("message", str_value(&message)),
                                ("at", Value::Arr(vec![])),
                            ]));
                        }
                        crate::errors_ingest::observe_session(&account, "auto_reopen_parked", &message);
                    }
                }
                ReopenVerdict::Reopen => {
                    state.attempts.push(now);
                    let reason = job
                        .inner
                        .try_lock()
                        .ok()
                        .and_then(|inner| inner.last_error.as_ref().map(|error| error.get("message").as_str().unwrap_or("").to_string()))
                        .unwrap_or_default();
                    let why = format!("disconnected for {:.0}s and idle ({})", now - state.since.unwrap_or(now), if reason.is_empty() { "no error recorded" } else { reason.as_str() });
                    crate::logln!("auto-reopen {account}: {why}, redeploying");
                    crate::errors_ingest::observe_session(&account, "auto_reopen", &why);
                    let reply = self.redeploy_job(&account);
                    if reply.get("ok").as_bool() == Some(true) {
                        state.since = None;
                    } else {
                        let error = reply.get("error").as_str().unwrap_or("redeploy failed").to_string();
                        crate::logln!("auto-reopen {account}: failed: {error}");
                        crate::errors_ingest::observe_session(&account, "auto_reopen_failed", &error);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn verdict(registered: bool, status: &str, paused: bool, held: bool, staff: bool, state: &mut ReopenState, now: f64) -> ReopenVerdict {
        reopen_verdict(registered, &Status::parse(status), paused, held, staff, state, now)
    }

    #[test]
    fn grace_then_reopen() {
        let mut state = ReopenState::default();
        assert_eq!(verdict(true, "disconnected", false, false, false, &mut state, 1000.0), ReopenVerdict::Wait);
        assert_eq!(verdict(true, "disconnected", false, false, false, &mut state, 1119.0), ReopenVerdict::Wait);
        assert_eq!(verdict(true, "disconnected", false, false, false, &mut state, 1120.0), ReopenVerdict::Reopen);
    }

    #[test]
    fn reconnected_resets_the_grace() {
        let mut state = ReopenState::default();
        verdict(true, "disconnected", false, false, false, &mut state, 1000.0);
        assert_eq!(verdict(true, "idle", false, false, false, &mut state, 1050.0), ReopenVerdict::Leave);
        assert_eq!(verdict(true, "disconnected", false, false, false, &mut state, 1200.0), ReopenVerdict::Wait, "grace restarts");
    }

    #[test]
    fn operator_close_paused_held_and_staff_never_reopen() {
        let mut state = ReopenState::default();
        verdict(true, "disconnected", false, false, false, &mut state, 0.0);
        assert_eq!(verdict(false, "disconnected", false, false, false, &mut state, 5000.0), ReopenVerdict::Leave, "closed by the operator: job gone");
        for (paused, held, staff) in [(true, false, false), (false, true, false), (false, false, true)] {
            let mut state = ReopenState::default();
            assert_eq!(verdict(true, "disconnected", paused, held, staff, &mut state, 0.0), ReopenVerdict::Leave);
            assert_eq!(verdict(true, "disconnected", paused, held, staff, &mut state, 5000.0), ReopenVerdict::Leave);
        }
    }

    #[test]
    fn repeated_reopens_park_then_the_window_forgets() {
        let mut state = ReopenState::default();
        verdict(true, "disconnected", false, false, false, &mut state, 0.0);
        state.attempts = vec![100.0, 400.0, 700.0];
        assert_eq!(verdict(true, "disconnected", false, false, false, &mut state, 800.0), ReopenVerdict::Park);
        assert_eq!(verdict(true, "disconnected", false, false, false, &mut state, 2100.0), ReopenVerdict::Reopen, "old attempts aged out");
    }
}

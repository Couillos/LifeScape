#![forbid(unsafe_code)]
//! A need that left with its method (`planner::need_withdraw`): the open
//! input obtains of a level climb whose picked method burns none of their
//! object leave the graph (`need_gone`), so the orphan sweep
//! (`brain_market::release_orphan_needs`) closes their bids. The same
//! readers as the session resize (`brain_plan_read`); never a price rule.

use lifescape_json::Value;
use lifescape_planner::Life;

/// Withdraws the unneeded input obtains of `life`; true when a node
/// changed (the caller saves).
pub(crate) fn withdraw_unneeded_inputs(life: &mut Life, live: &Value, deps: &crate::brain_deps::BrainDeps) -> bool {
    // Fast exit: no open climb with an open input obtain, nothing to read.
    if !lifescape_planner::session_resize::has_open_climb_inputs(life) {
        return false;
    }
    let view = crate::brain_plan_read::BotView::of(life);
    let level_of = |skill: &str| crate::brain_succession::live_level(live, skill);
    let gone = crate::brain_plan_read::with_plan_read(&view, live, |read| lifescape_planner::need_withdraw::withdraw_unneeded_inputs(life, &level_of, read.rate), deps);
    for (id, item) in &gone {
        crate::brain::push_history(life, id, lifescape_planner::need_withdraw::NEED_GONE);
        crate::logln!("brain {}: {id} withdrawn: its climb's method burns no {item} any more, the bid goes ({})", life.account, lifescape_planner::need_withdraw::NEED_GONE);
    }
    !gone.is_empty()
}

#[cfg(test)]
#[path = "brain_need_gone_tests.rs"]
mod tests;

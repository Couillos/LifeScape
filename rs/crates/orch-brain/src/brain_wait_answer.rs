#![forbid(unsafe_code)]
//! The hybrid (user 2026-11-20, « oui implémente ça »): an ambition goal
//! that waits on a buy sets itself aside for a market answer of ANY
//! trade (rule and live numbers: `lifescape_planner::bid_trade` module
//! doc). Trigger: the goal comes from one of the ambition's milestones
//! (or is a side goal), no node runs, nothing but waits is ready (the
//! filler's moment, `brain_launch`), and the current goal waits on
//! something out of the bot's hands: a parked buy for one filler window
//! (`brain_filler::FILLER_TICKS`) at least (a buy that fills at once
//! never sets the goal aside), or every site of its method full or
//! cooled (`cooldown::waiting_nodes`, the cooldown outlasts the window). A
//! whole-market lot must pay now (`brain_bids::whole_market_lot`), else
//! the filler runs as before.
//!
//! Set aside: the goal's work is abandoned except the buys really posted
//! (they stay on the book, their fill lands in the bank,
//! `abandon_goal_work`), the milestone link is dropped BEFORE the close
//! (`on_goal_closed` reads `Unlinked`: the milestone is neither done nor
//! blocked), the close is a plain `done:`, then the draw weighs the whole
//! market (`draw_next_with(.., true)`); an answer drawn so is marked
//! `wait_answer:<origin>` (never given back as off the trade). The draw
//! after the answer returns to the ambition (the buy left on the book is
//! no work of the answer: `lifecycle::earlier_wait`, the answer's graph
//! finishes without it): a level milestone resumes from the live levels;
//! a production milestone is credited with what its goal made
//! (`bid_trade::credit_made`) and asks the rest only.
//!
//! An EQUIP milestone (user 2026-11-26, « ne pas bloquer la magie si une
//! pièce d'équipement est introuvable ») is set aside differently when
//! its goal has a buy really posted and the ambition has another
//! drawable non-equip milestone: the buy stays on the book, a marker
//! (`lifescape_planner::equip_buy_wait`) makes the draw skip the equip
//! milestone while the buy is unfilled, and the draw goes to that next
//! milestone (level, production) BEFORE any market answer (no lot check:
//! ambition before market); the market answer remains the fallback when
//! nothing else is drawable. Once the piece is in hand the equip goal is
//! drawn again and wears it. Live loop it ends: tom_king (13 M coins,
//! black_robe bid, magic 57 -> 60) set aside 12 times, 0 level in 24 h.
//!
//! The milestone's resource stays its own (user 2026-11-24,
//! `lifescape_planner::ambition_reserve`): the stock of its parked buys'
//! items is noted at the set-aside; once the bot holds more, the answer
//! closes at the next idle pick (`resume_when_filled`) and the draw
//! returns to the milestone, no market answer weighed in between.

use lifescape_json::Value;
use lifescape_planner::Life;

/// Last error of the nodes a set-aside goal abandons.
pub const WAIT_CAUSE: &str = "ambition goal set aside: it waits on a buy, a market answer meanwhile";

/// Last error of the nodes a closed answer abandons when the milestone's
/// resource arrived.
pub const RESUME_CAUSE: &str = "answer closed: the set-aside milestone's resource is in hand";

fn now_secs() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|span| span.as_secs() as i64).unwrap_or(0)
}

/// Sets the waiting ambition goal aside for a whole-market answer when
/// the module's trigger holds. True when the life changed (save it).
pub(crate) fn answer_while_waiting(life: &mut Life, live: &Value, deps: &crate::brain_deps::BrainDeps) -> bool {
    let now = now_secs();
    let ticks_since = |stamp: i64| crate::brain_stuck::seconds_to_ticks(now - stamp);
    set_aside_with(life, live, &ticks_since, &|life| crate::brain_bids::whole_market_lot(life, live, deps), &mut |life| crate::brain_succession::draw_next_with(life, live, true, deps), deps)
}

/// The set-aside milestone's resource is in hand (the parked buy filled,
/// `ambition_reserve::resource_in_hand`) while an answer runs: the answer
/// is closed at this safe point (no node runs: the pick is idle, a node
/// ends its own budget first) and the draw returns to the milestone, no
/// market answer weighed (`brain_succession::draw_next_with`). True when
/// the life changed (save it).
pub(crate) fn resume_when_filled(life: &mut Life, live: &Value, deps: &crate::brain_deps::BrainDeps) -> bool {
    if life.active.is_some() || lifescape_planner::goal_closed(&life.history) {
        return false;
    }
    let Some((item, gained)) = in_hand(life, live) else { return false };
    let answer = life.goal_origin.clone().unwrap_or_default();
    let abandoned = lifescape_planner::abandon_goal_work(life, RESUME_CAUSE);
    lifescape_planner::normalize(life);
    crate::logln!("brain {}: milestone resource in hand ({gained} {item} gained since it was set aside): answer {answer} closed, {} nodes abandoned: {}", life.account, abandoned.len(), abandoned.join(","));
    crate::brain_succession::close_goal(life, live, false, deps);
    match crate::brain_succession::draw_next_with(life, live, false, deps) {
        Some(label) => crate::logln!("brain {}: back to the ambition: next goal {label}", life.account),
        None => crate::logln!("brain {}: nothing drawable back to the ambition (see the reason above)", life.account),
    }
    lifescape_planner::normalize(life);
    true
}

/// The reserved item the bot holds above its stock at the set-aside, with
/// the units gained (`ambition_reserve::resource_in_hand`).
pub(crate) fn in_hand(life: &Life, live: &Value) -> Option<(String, i64)> {
    let held_of = |item: &str| crate::brain_ambition::live_count(live, item);
    lifescape_planner::ambition_reserve::resource_in_hand(life, &held_of)
}

/// True when the trigger holds (module doc), the lot aside.
fn waits_long(life: &Life, ticks_since: &dyn Fn(i64) -> u64) -> bool {
    if life.active.is_some() || lifescape_planner::quoting(life) || lifescape_planner::is_alcher(life) {
        return false;
    }
    let Some(origin) = life.goal_origin.as_deref() else { return false };
    let milestone = life.ambition.as_ref().is_some_and(|held| held.milestones.iter().any(|stone| stone.id == origin));
    let side = origin.starts_with(lifescape_planner::SIDE_PREFIX);
    if !(milestone || side) || lifescape_planner::goal_closed(&life.history) {
        return false;
    }
    // The current goal's own waits only: one left on the book by an
    // earlier goal (`earlier_wait`) never sets the next one aside.
    let floor = life.memory.floor.unwrap_or(0);
    let current = |id: &str| lifescape_planner::lifecycle_retire::node_number(id).is_some_and(|number| number >= floor);
    // Every site full or cooled (live 2026-11-20 08:43 -> 09:43 UTC: 13
    // miners on gold and adamantite rocks, fillers 30 %): the wait lasts
    // the cooldown (`COOL_TICKS`, above one filler window), long at once.
    let cooled = lifescape_planner::cooldown::cooled_keys(&life.history, ticks_since);
    if lifescape_planner::cooldown::waiting_nodes(&life.history, &cooled).iter().any(|id| current(id)) {
        return true;
    }
    crate::brain_filler::parked_waits(life)
        .iter()
        .filter(|(_, id, _)| current(id))
        .map(|(_, _, since)| ticks_since(*since + crate::downtime::overlap(*since, now_secs())))
        .max()
        .is_some_and(|waited| waited >= crate::brain_filler::FILLER_TICKS)
}

/// `answer_while_waiting` with the lot check and the draw given (tests).
fn set_aside_with(life: &mut Life, live: &Value, ticks_since: &dyn Fn(i64) -> u64, lot_ready: &dyn Fn(&Life) -> bool, draw: &mut dyn FnMut(&mut Life) -> Option<String>, deps: &crate::brain_deps::BrainDeps) -> bool {
    if !waits_long(life, ticks_since) {
        return false;
    }
    let milestone = life.goal_origin.clone().unwrap_or_default();
    let held_of = |item: &str| crate::brain_ambition::live_count(live, item);
    // The equip milestone's buy stays, the ambition goes on (module doc):
    // no lot check, the next milestone is no market lot.
    let equip_wait = lifescape_planner::equip_buy_wait::is_equip_milestone(life, &milestone)
        && lifescape_planner::equip_buy_wait::has_other_work(life, &milestone)
        && lifescape_planner::equip_buy_wait::wait_entry(life, &milestone, &held_of).is_some();
    if !equip_wait && !lot_ready(life) {
        return false;
    }
    let marker = equip_wait.then(|| lifescape_planner::equip_buy_wait::wait_entry(life, &milestone, &held_of)).flatten();
    // A production milestone keeps what its goal made (the redraw asks
    // the rest only, `goal_for_milestone`).
    let credited = lifescape_planner::bid_trade::credit_made(life, &milestone);
    // Unlinked BEFORE the close: the milestone is neither done nor blocked.
    life.goal_origin = None;
    let abandoned = lifescape_planner::abandon_goal_work(life, WAIT_CAUSE);
    lifescape_planner::normalize(life);
    // What its parked buys wait for stays the milestone's (`ambition_reserve`).
    if let Some(entry) = lifescape_planner::ambition_reserve::reserve_entry(life, &held_of) {
        crate::brain::push_history(life, "goal", &entry);
    }
    if let Some(marker) = &marker {
        crate::brain::push_history(life, "goal", marker);
        crate::logln!("brain {}: equip milestone {milestone} waits on a buy that stays on the book ({marker}): the ambition's next milestone before any market answer", life.account);
    }
    crate::logln!(
        "brain {}: milestone {milestone} waits on a buy, set aside for a market answer ({credited} units credited); {} nodes abandoned: {}",
        life.account,
        abandoned.len(),
        abandoned.join(",")
    );
    crate::brain_succession::close_goal(life, live, false, deps);
    let drawn = draw(life);
    let origin = life.goal_origin.clone().unwrap_or_default();
    if drawn.is_some() && origin.starts_with(lifescape_planner::bid_response::BID_PREFIX) {
        crate::brain::push_history(life, "goal", &format!("{}{origin}", lifescape_planner::bid_trade::WAIT_ANSWER_TAG));
    }
    match drawn {
        Some(label) => crate::logln!("brain {}: next goal {label} while milestone {milestone} waits", life.account),
        None => crate::logln!("brain {}: nothing drawable while milestone {milestone} waits (see the reason above)", life.account),
    }
    lifescape_planner::normalize(life);
    true
}

#[cfg(test)]
#[path = "brain_wait_answer_tests.rs"]
mod tests;

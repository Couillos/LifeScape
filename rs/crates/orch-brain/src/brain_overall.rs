#![forbid(unsafe_code)]
//! The overall bot's goal draw, brain side (user decision 2026-11-24:
//! « leur objectif est d'être 1er au highscore donc ils n'utilisent le
//! marché que pour prendre des raccourcis »; currency and rules in
//! `lifescape_planner::overall_goal`).
//!
//! At a goal boundary the bot weighs, in highscore progress per tick
//! (levels while a skill is below 99, XP once all are 99): (a) the direct
//! climb, (b) the spend goal, (c) the best market lot, (d) a lot with a
//! training first ("toward" an activity). The best rate wins, the direct
//! climb on a tie. Origins: `overall:climb`, `spend:<skill>`, and for a
//! lot the usual `bid:<item>` (the bid releases keep guarding it) plus the
//! history tag `overall:market:<item>` / `overall:toward:<item>`.
//!
//! The running goal is re-weighed (2026-11-25) at the idle pick every
//! `REVIEW_TICKS`, the first review that long after the draw: a money
//! goal (c, d) and a spend goal against the direct climb, a goal the draw
//! does not produce (old rule) redrawn once, a climb never. The money goal
//! is weighed by `brain_bids::held_lot` (no draw-only gate) (`review_goal`, the safe point of
//! `brain_wait_answer::resume_when_filled`): when the lot no longer beats
//! the direct climb (the price fell, the bids filled, the lot cannot be
//! made now) its work is abandoned, no ban, and the draw goes back to the
//! levels.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use lifescape_json::Value;
use lifescape_planner::bid_response::{Opportunity, BID_PREFIX};
use lifescape_planner::overall_goal::{best_rate, buy, current_money_item, direct_climb, lot_worth, spend_worth, Climb, Currency, Line, Lot, Worth, ABANDON_CAUSE, ABANDON_TAG, CLIMB_ORIGIN, MARKET_TAG, TOWARD_TAG};
use lifescape_planner::spend_goal::SPEND_PREFIX;
use lifescape_planner::{GoalKind, Life};

use crate::brain_spend::Lines;

/// Ticks between two reviews of a running money goal.
pub(crate) const REVIEW_TICKS: u64 = 1200;

/// Lots weighed per draw (the best coin rates first).
const LOTS_WEIGHED: usize = 12;

fn tags() -> &'static Mutex<HashMap<String, String>> {
    static TABLE: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
    TABLE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn reviews() -> &'static Mutex<HashMap<String, i64>> {
    static TABLE: OnceLock<Mutex<HashMap<String, i64>>> = OnceLock::new();
    TABLE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// True for a bot whose ambition is the overall highscore.
pub(crate) fn is_overall(life: &Life) -> bool {
    life.ambition.as_ref().is_some_and(|ambition| ambition.kind == lifescape_planner::OVERALL)
}

/// The history tag of the money goal just drawn for `account`, once
/// (`brain_succession::draw_next_with` files it after the goal's entry).
pub(crate) fn take_money_tag(account: &str) -> Option<String> {
    tags().lock().unwrap_or_else(|poisoned| poisoned.into_inner()).remove(account)
}

/// A direct line: its time is the normal training score (ticks per XP,
/// the coins it spends counted at the bot's time value).
fn direct_line(found: Option<lifescape_planner::spend_goal::SpendLine>) -> Option<Line> {
    found.map(|line| Line { coins_per_xp: line.cost_per_xp, ticks_per_xp: line.score })
}

/// A bought line: its own ticks only, its coins are paid by the lot.
fn bought_line(found: Option<lifescape_planner::spend_goal::SpendLine>) -> Option<Line> {
    found.map(|line| Line { coins_per_xp: line.cost_per_xp, ticks_per_xp: line.ticks_per_xp })
}

/// A lot as the planner prices it: what it nets, its ticks, its training;
/// a lot with a training is repeated `TRAINING_AMORTIZE_LOTS` times (the
/// number of lots one training serves, `market_value`).
fn lot_of(found: &Opportunity) -> Lot {
    let repeats = if found.unit.train.is_empty() { 1.0 } else { lifescape_planner::market_value::TRAINING_AMORTIZE_LOTS };
    Lot { net_coins: found.revenue - found.spent, ticks: found.ticks, train: found.unit.train.clone(), repeats }
}

fn describe(worth: &Worth, currency: Currency) -> String {
    let bought = worth.bought.as_ref().map(|found| format!(", {:.0} coins buy {:.1} {} in {}", found.cost, found.progress, currency.unit(), found.skill)).unwrap_or_default();
    format!("{:.2e} {}/tick ({:.1} {} in {:.0} ticks{bought})", worth.rate(), currency.unit(), worth.progress, currency.unit(), worth.ticks)
}

/// The best lot of the whole market in the bot's currency, with its worth.
fn best_lot(life: &Life, live: &Value, deps: &crate::brain_deps::BrainDeps, currency: Currency, lines: &Lines) -> Option<(Opportunity, f64, Worth)> {
    let direct = |skill: &str, level: u8| direct_line((lines.line)(skill, level, false, false));
    let buying = |skill: &str, level: u8| bought_line((lines.line)(skill, level, true, false));
    let mut best: Option<(Opportunity, f64, Worth)> = None;
    for (found, rate) in crate::brain_bids::ranked_lots(life, live, deps).into_iter().take(LOTS_WEIGHED) {
        let Some(worth) = lot_worth(currency, &lot_of(&found), lines.level_of, &direct, &buying) else { continue };
        if best.as_ref().is_none_or(|(_, _, known)| worth.rate() > known.rate()) {
            best = Some((found, rate, worth));
        }
    }
    best
}

fn banned(life: &Life) -> Vec<String> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|span| span.as_secs() as i64).unwrap_or(0);
    lifescape_planner::banned_skills(&life.history, &|stamp| crate::brain_stuck::seconds_to_ticks(now - stamp))
}

fn direct_of(life: &Life, lines: &Lines, currency: Currency) -> Option<Climb> {
    let direct = |skill: &str, level: u8| direct_line((lines.line)(skill, level, false, false));
    direct_climb(currency, lines.level_of, &banned(life), &direct)
}

/// The goal of an overall bot's draw (module doc); `None` when it is not
/// an overall bot, no guide or line serves the weighing, or at all-99 no
/// lot beats the direct XP rate (an XP goal has no node kind: the planner's
/// own result follows, as before).
pub(crate) fn draw_goal(life: &Life, live: &Value, deps: &crate::brain_deps::BrainDeps) -> Option<(GoalKind, String)> {
    if !is_overall(life) {
        return None;
    }
    crate::brain_spend::with_lines(life, live, deps, |lines| decide(life, live, deps, lines)).flatten()
}

fn decide(life: &Life, live: &Value, deps: &crate::brain_deps::BrainDeps, lines: &Lines) -> Option<(GoalKind, String)> {
    let currency = Currency::of(lines.level_of);
    let climb = direct_of(life, lines, currency)?;
    let climb_goal = (currency == Currency::Levels).then(|| (GoalKind::MaxSkills { skills: vec![climb.skill.clone()], level: climb.target }, CLIMB_ORIGIN.to_string()));
    // (b) the spend goal.
    let spend = crate::brain_spend::spend_plan_for(life, live, deps).and_then(|draw| {
        let worth = spend_worth(currency, draw.plan.from, draw.plan.target, draw.plan.ticks_per_xp)?;
        Some((draw, worth))
    });
    // (c, d) the best market lot.
    let lot = best_lot(life, live, deps, currency, lines);
    let rates = [climb.rate(), spend.as_ref().map(|(_, worth)| worth.rate()).unwrap_or(0.0), lot.as_ref().map(|(_, _, worth)| worth.rate()).unwrap_or(0.0)];
    let chosen = best_rate(&rates).unwrap_or(0);
    let lot_text = lot.as_ref().map(|(found, _, worth)| format!("lot {} {}", found.item, describe(worth, currency))).unwrap_or_else(|| "no lot".to_string());
    let spend_text = spend.as_ref().map(|(draw, worth)| format!("spend {} {}->{} {}", draw.plan.skill, draw.plan.from, draw.plan.target, describe(worth, currency))).unwrap_or_else(|| "no spend".to_string());
    let verdict = |name: &str| format!("brain {}: overall draw ({}): direct {} {}->{} {:.2e} {}/tick; {spend_text}; {lot_text}; chosen {name}", life.account, currency.unit(), climb.skill, climb.from, climb.target, climb.rate(), currency.unit());
    match chosen {
        1 => {
            let (draw, _) = spend?;
            crate::logln!("{}", verdict(&format!("spend:{}", draw.plan.skill)));
            stamp_review(&life.account);
            Some(crate::brain_spend::spend_goal_of(&draw))
        }
        2 => {
            let (found, rate, _) = lot?;
            let toward = !found.unit.train.is_empty();
            let tag = format!("{}{}", if toward { TOWARD_TAG } else { MARKET_TAG }, found.item);
            crate::logln!("{}", verdict(&tag));
            tags().lock().unwrap_or_else(|poisoned| poisoned.into_inner()).insert(life.account.clone(), tag);
            stamp_review(&life.account);
            Some(crate::brain_bids::take_lot(life, &found, rate, deps))
        }
        _ => {
            crate::logln!("{}", verdict(CLIMB_ORIGIN));
            if climb_goal.is_none() {
                crate::logln!("brain {}: every skill is 99, the direct XP climb has no goal kind yet: the planner's own result follows", life.account);
            }
            climb_goal
        }
    }
}

/// What the review makes of the running goal of an overall bot.
enum Verdict {
    /// Keep it (a climb, a lot or spend that still beats the direct climb).
    Keep,
    /// Give it back: what is said in the log, the history mark.
    GiveBack { kind: &'static str, mark: String, now: String },
}

/// Stamps the review clock of `account` (the draw of a lot or a spend
/// goal: its first review comes `REVIEW_TICKS` later, not at the very next
/// idle pick).
fn stamp_review(account: &str) {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|span| span.as_secs() as i64).unwrap_or(0);
    reviews().lock().unwrap_or_else(|poisoned| poisoned.into_inner()).insert(account.to_string(), now);
}

/// True when the review of `account` is due (and stamps it).
fn review_due(account: &str, every: i64) -> bool {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|span| span.as_secs() as i64).unwrap_or(0);
    let mut table = reviews().lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if table.get(account).is_some_and(|last| now - last < every) {
        return false;
    }
    table.insert(account.to_string(), now);
    true
}

/// Re-weighs the running goal of an overall bot at the idle pick, every
/// `REVIEW_TICKS`, and gives it back (no ban) when the overall rule would
/// not draw it, then draws again. True when the life changed (save it).
/// (a) A goal the overall draw does not produce (drawn by the old rule: no
/// origin, a plain `bid:`) is redrawn once; (b) a spend goal or a money lot
/// no longer beating the direct climb goes back to the levels (the price
/// fell, the bids filled); (c) a climb (`overall:climb`) is never
/// re-weighed: it already targets the next round of levels, a review
/// would bounce between skills.
pub(crate) fn review_goal(life: &mut Life, live: &Value, deps: &crate::brain_deps::BrainDeps) -> bool {
    if !is_overall(life) || life.active.is_some() || lifescape_planner::goal_closed(&life.history) {
        return false;
    }
    let origin = life.goal_origin.clone().unwrap_or_default();
    if origin == CLIMB_ORIGIN {
        return false;
    }
    let every = (REVIEW_TICKS.saturating_mul(deps.clock.tick_ms()) / 1000) as i64;
    let money = current_money_item(&life.history);
    let spend_skill = origin.strip_prefix(SPEND_PREFIX).map(str::to_string);
    let verdict = if origin.starts_with(BID_PREFIX) && money.is_some() {
        if !review_due(&life.account, every) {
            return false;
        }
        let (toward, item) = money.expect("checked above");
        weigh_lot(life, live, deps, toward, &item)
    } else if let Some(skill) = spend_skill {
        if !review_due(&life.account, every) {
            return false;
        }
        weigh_spend(life, live, deps, &skill)
    } else {
        if !review_due(&life.account, every) {
            return false;
        }
        legacy_verdict(life, live, deps, &origin)
    };
    let Verdict::GiveBack { kind, mark, now } = verdict else { return false };
    let abandoned = lifescape_planner::abandon_goal_work(life, ABANDON_CAUSE);
    lifescape_planner::normalize(life);
    crate::logln!("brain {}: overall {kind} given back: {now}, no ban, {} nodes abandoned: {}", life.account, abandoned.len(), abandoned.join(","));
    crate::brain::push_history(life, "goal", &format!("{ABANDON_TAG}{mark}"));
    crate::brain_succession::close_goal(life, live, false, deps);
    match crate::brain_succession::draw_next_with(life, live, false, deps) {
        Some(label) => crate::logln!("brain {}: back to the levels: next goal {label}", life.account),
        None => crate::logln!("brain {}: nothing drawable after giving back {mark} (see the reason above)", life.account),
    }
    lifescape_planner::normalize(life);
    true
}

/// A goal the overall draw does not produce: given back when the overall
/// draw has a climb to offer (levels below 99 and a line), else kept (at
/// all-99 the planner's own result follows: no bounce).
fn legacy_verdict(life: &Life, live: &Value, deps: &crate::brain_deps::BrainDeps, origin: &str) -> Verdict {
    let climbable = crate::brain_spend::with_lines(life, live, deps, |lines| {
        let currency = Currency::of(lines.level_of);
        currency == Currency::Levels && direct_of(life, lines, currency).is_some()
    })
    .unwrap_or(false);
    if !climbable {
        return Verdict::Keep;
    }
    let shown = if origin.is_empty() { "no origin" } else { origin };
    Verdict::GiveBack { kind: "legacy goal", mark: format!("legacy:{shown}"), now: format!("legacy goal ({shown}) redrawn by the overall rule") }
}

/// The money lot `item` the bot holds, weighed again against the direct
/// climb (`brain_bids::held_lot`: its own claim and inputs under purchase
/// are counted, no draw-only gate).
fn weigh_lot(life: &Life, live: &Value, deps: &crate::brain_deps::BrainDeps, toward: bool, item: &str) -> Verdict {
    let weighed = crate::brain_spend::with_lines(life, live, deps, |lines| {
        let currency = Currency::of(lines.level_of);
        let climb = direct_of(life, lines, currency)?;
        let direct = |skill: &str, level: u8| direct_line((lines.line)(skill, level, false, false));
        let buying = |skill: &str, level: u8| bought_line((lines.line)(skill, level, true, false));
        let worth = crate::brain_bids::held_lot(life, live, item, deps).and_then(|found| lot_worth(currency, &lot_of(&found), lines.level_of, &direct, &buying));
        Some((currency, climb, worth))
    })
    .flatten();
    let Some((currency, climb, worth)) = weighed else { return Verdict::Keep };
    let lot_rate = worth.as_ref().map(Worth::rate).unwrap_or(0.0);
    if lot_rate > climb.rate() {
        return Verdict::Keep;
    }
    let now = worth.as_ref().map(|found| describe(found, currency)).unwrap_or_else(|| "not makeable or no longer paid".to_string());
    Verdict::GiveBack {
        kind: if toward { "money goal toward" } else { "money goal market" },
        mark: item.to_string(),
        now: format!("{item}: {now} vs direct {} {} {:.2e} {}/tick", climb.skill, climb.from, climb.rate(), currency.unit()),
    }
}

/// The running spend goal `spend:<skill>`: what its remaining climb makes
/// per tick (the bought line of the skill at its level now, the coins are
/// paid by the wallet) against the direct climb.
fn weigh_spend(life: &Life, live: &Value, deps: &crate::brain_deps::BrainDeps, skill: &str) -> Verdict {
    let GoalKind::MaxSkills { level: target, .. } = &life.goal else { return Verdict::Keep };
    let target = *target;
    let weighed = crate::brain_spend::with_lines(life, live, deps, |lines| {
        let currency = Currency::of(lines.level_of);
        let climb = direct_of(life, lines, currency)?;
        let from = (lines.level_of)(skill);
        if from >= target {
            return None;
        }
        let worth = bought_line((lines.line)(skill, from, true, false)).and_then(|line| spend_worth(currency, from, target, line.ticks_per_xp));
        Some((currency, climb, from, worth))
    })
    .flatten();
    let Some((currency, climb, from, worth)) = weighed else { return Verdict::Keep };
    let rate = worth.as_ref().map(Worth::rate).unwrap_or(0.0);
    if rate > climb.rate() {
        return Verdict::Keep;
    }
    let now = worth.as_ref().map(|found| describe(found, currency)).unwrap_or_else(|| "no line serves it now".to_string());
    Verdict::GiveBack {
        kind: "spend goal",
        mark: format!("spend:{skill}"),
        now: format!("spend {skill} {from}->{target}: {now} vs direct {} {} {:.2e} {}/tick", climb.skill, climb.from, climb.rate(), currency.unit()),
    }
}

/// What `coins` would buy now (a test and log helper): levels or XP.
#[allow(dead_code)]
pub(crate) fn coins_worth(life: &Life, live: &Value, deps: &crate::brain_deps::BrainDeps, coins: f64) -> Option<String> {
    crate::brain_spend::with_lines(life, live, deps, |lines| {
        let currency = Currency::of(lines.level_of);
        let buying = |skill: &str, level: u8| bought_line((lines.line)(skill, level, true, false));
        buy(currency, coins, lines.level_of, &buying).map(|found| format!("{:.1} {} in {}", found.progress, currency.unit(), found.skill))
    })
    .flatten()
}

#[cfg(test)]
#[path = "brain_overall_tests.rs"]
mod tests;

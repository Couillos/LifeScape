//! The gear plan's choice of pieces (split from `gear_plan`): per slot,
//! the upgrades the bot may wear, ranked by their combat gain against
//! the foes it fights or climbs toward (`gear_target`), then the budget
//! step-down (`gear_budget`).

use lifescape_gamedata::equipment::Wearable;
use lifescape_gamedata::gear::{score, wieldable, Style, SHIELD};

use crate::gear_plan::{candidates, is_tool, quest_points, reachable_with, GearWant, PLAN_SLOTS};
use crate::gear_target::Frame;

/// What a plan reads (one bundle, not eight arguments).
pub struct Inputs<'a> {
    pub style: Style,
    pub levels: &'a [(&'a str, i64)],
    pub quests_done: &'a [&'a str],
    pub owned: &'a [String],
    pub price_of: &'a dyn Fn(&str) -> i64,
    pub allowed: &'a dyn Fn(&str) -> bool,
}

/// Combat gain is stored as thousandths of the target's worth (`GearWant::gain`).
const GAIN_SCALE: f64 = 1000.0;

/// The best owned wearable per slot the bot may wear now (flat style score).
fn worn_set(inputs: &Inputs) -> Vec<Wearable> {
    let mut best: Vec<(i64, Wearable)> = Vec::new();
    for name in inputs.owned.iter().filter(|name| !is_tool(name)) {
        let Some(entry) = lifescape_gamedata::equipment::by_name(name) else { continue };
        let value = score(&entry, inputs.style);
        if value <= 0 || !wieldable(&entry, inputs.levels, inputs.quests_done) || !PLAN_SLOTS.contains(&entry.wearpos) {
            continue;
        }
        match best.iter_mut().find(|(_, held)| held.wearpos == entry.wearpos) {
            Some(slot) if slot.0 >= value => {}
            Some(slot) => *slot = (value, entry),
            None => best.push((value, entry)),
        }
    }
    best.into_iter().map(|(_, entry)| entry).collect()
}

/// `base` with `piece` in its slot.
fn swapped(base: &[Wearable], piece: &Wearable) -> Vec<Wearable> {
    let mut out: Vec<Wearable> = base.iter().filter(|held| held.wearpos != piece.wearpos).cloned().collect();
    out.push(piece.clone());
    out
}

/// One upgrade option of a slot: item, scaled gain, relative gain, price.
struct Option_ {
    item: String,
    gain: i64,
    relative: f64,
    price: i64,
}

/// `plan_gear_from` against the foes the ladder rates for this bot.
pub fn plan_gear_from(
    style: Style,
    levels: &[(&str, i64)],
    quests_done: &[&str],
    owned: &[String],
    budget: i64,
    price_of: &dyn Fn(&str) -> i64,
    allowed: &dyn Fn(&str) -> bool,
) -> Vec<GearWant> {
    if budget < 1 {
        return Vec::new();
    }
    let inputs = Inputs { style, levels, quests_done, owned, price_of, allowed };
    let frame = Frame::for_bot(style, levels, &worn_set(&inputs));
    plan_for_frame(&inputs, &frame, budget)
}

/// The plan for an explicit frame (targets included): tests and the
/// brain share it.
pub fn plan_for_frame(inputs: &Inputs, frame: &Frame, budget: i64) -> Vec<GearWant> {
    if budget < 1 {
        return Vec::new();
    }
    let base = worn_set(inputs);
    let base_worth = frame.worth(&base);
    let points = quest_points(inputs.quests_done);
    let mut slots: Vec<(i64, bool, Vec<Option_>)> = Vec::new();
    for wearpos in PLAN_SLOTS {
        if inputs.style == Style::Ranged && wearpos == SHIELD {
            continue;
        }
        let held = base.iter().find(|piece| piece.wearpos == wearpos);
        let mut ranked: Vec<(f64, &crate::gear_plan::GearPiece)> = Vec::new();
        for piece in candidates(inputs.style).iter().filter(|piece| piece.wearpos == wearpos) {
            if !wieldable(&piece.entry, inputs.levels, inputs.quests_done) || inputs.owned.contains(&piece.item) || !(inputs.allowed)(&piece.item) || !reachable_with(&piece.item, points) {
                continue;
            }
            let delta = if frame.has_targets() {
                frame.worth(&swapped(&base, &piece.entry)) - base_worth
            } else {
                (piece.score - held.map_or(0, |held| score(held, inputs.style))) as f64 / GAIN_SCALE
            };
            if delta > 1e-9 {
                ranked.push((delta, piece));
            }
        }
        ranked.sort_by(|left, right| right.0.total_cmp(&left.0).then_with(|| left.1.item.cmp(&right.1.item)));
        let mut options: Vec<Option_> = Vec::new();
        for (delta, piece) in ranked {
            // Strictly cheaper than every better one: a dearer, weaker
            // piece is never a step down.
            let price = (inputs.price_of)(&piece.item).max(1);
            if options.last().is_none_or(|last| price < last.price) {
                options.push(Option_ { item: piece.item.clone(), gain: (delta * GAIN_SCALE).round().max(1.0) as i64, relative: delta / (base_worth.abs() + delta), price });
            }
        }
        if !options.is_empty() {
            slots.push((wearpos, held.is_some(), options));
        }
    }
    let shape: Vec<(bool, Vec<i64>)> = slots.iter().map(|(_, held, options)| (*held, options.iter().map(|option| option.price).collect())).collect();
    let picks = crate::gear_budget::step_down(&shape, budget);
    let total: i64 = picks.iter().zip(&slots).filter_map(|(pick, slot)| pick.map(|at| slot.2[at].price)).sum();
    if total < 1 {
        return Vec::new();
    }
    let mut wants = Vec::new();
    for (pick, (wearpos, _, options)) in picks.iter().zip(&slots) {
        let Some(at) = pick else { continue };
        let option = &options[*at];
        // The ceiling is the piece's share of the gear budget, nothing
        // else (user 2026-11-25: no income cap, no price band).
        let share = (i128::from(option.price) * i128::from(budget) / i128::from(total)) as i64;
        wants.push(GearWant { wearpos: *wearpos, item: option.item.clone(), gain: option.gain, expected: option.price, ceiling: share.max(option.price), uplift: option.relative });
    }
    wants
}

#[cfg(test)]
#[path = "gear_choice_tests.rs"]
mod tests;

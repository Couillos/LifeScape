//! The gear plan's choice of pieces (split from `gear_plan`): per slot,
//! the upgrades the bot may wear, ranked by their combat gain against
//! the foes it fights or climbs toward (`gear_target`), then the budget
//! step-down (`gear_budget`).

use lifescape_gamedata::equipment::Wearable;
use lifescape_gamedata::gear::{score, wieldable, Style, SHIELD, WEAPON};

use crate::gear_weapon::{best_set, flat_set, rank_weapons, swapped};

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

/// Owned wearables the bot may wear now (level and quest gates), tools out.
fn wearable_owned(inputs: &Inputs) -> Vec<Wearable> {
    inputs
        .owned
        .iter()
        .filter(|name| !is_tool(name))
        .filter_map(|name| lifescape_gamedata::equipment::by_name(name))
        .filter(|entry| wieldable(entry, inputs.levels, inputs.quests_done) && PLAN_SLOTS.contains(&entry.wearpos))
        .collect()
}

/// The set the bot wears from what it owns: the best piece per slot by
/// the flat style score, the melee weapon by the combat model
/// (`gear_weapon::rank_weapons` against `frame`'s foes, the same ranking
/// the equip script and `unworn_upgrade` use).
fn worn_set(inputs: &Inputs, frame: &Frame) -> Vec<Wearable> {
    let owned = wearable_owned(inputs);
    let flat = flat_set(inputs.style, &owned);
    if inputs.style != Style::Melee || !frame.has_targets() {
        return flat;
    }
    match rank_weapons(frame, &flat, &owned).first() {
        Some(top) => swapped(&flat, &top.piece),
        None => flat.into_iter().filter(|piece| piece.wearpos != lifescape_gamedata::gear::WEAPON).collect(),
    }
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
    let owned_wearables = wearable_owned(&inputs);
    let frame = best_set(style, levels, &owned_wearables).frame;
    plan_for_frame(&inputs, &frame, budget)
}

/// The plan for an explicit frame (targets included): tests and the
/// brain share it.
pub fn plan_for_frame(inputs: &Inputs, frame: &Frame, budget: i64) -> Vec<GearWant> {
    if budget < 1 {
        return Vec::new();
    }
    let base = worn_set(inputs, frame);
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
            // One notion of the best piece of a slot: what the equip
            // script wears and `kept_gear` keeps is the flat style score
            // (only the melee weapon is the combat model's). A piece the
            // model likes but the flat score ranks below the one held
            // would never be worn, then be sold as surplus and bought
            // again (live 2026-12-04: amulet of defence over the amulet
            // of magic, amulet of strength over defence, 200 steps/h).
            let model_ranked = inputs.style == Style::Melee && wearpos == WEAPON;
            if !model_ranked && piece.score <= held.map_or(0, |held| score(held, inputs.style)) {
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

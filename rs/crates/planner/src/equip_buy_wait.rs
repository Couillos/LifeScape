//! An equip milestone that waits on a buy nobody fills does not hold the
//! ambition back (user 2026-11-26, « ne pas bloquer la magie si une pièce
//! d'équipement est introuvable »).
//!
//! Live 2026-11-25/26 (tom_king, mage, 13 M coins, magic 57: milestone m1
//! « équiper le meilleur magic » on a black_robe bid nobody fills, then
//! magic 60 and 70 pending): `brain_wait_answer` set m1 aside for a market
//! answer, the draw after the answer returned to m1 (first drawable of the
//! ladder), which waited again: 12 set-asides, 0 magic levels in 24 h
//! (lily_north, m7: 17).
//!
//! Rule: when the Equip milestone is set aside waiting on its parked buys,
//! the buys STAY on the book (priority kept, cancelling was rejected) and a
//! marker is written (`equip_wait:<milestone>|<item>=<units held>,..`, the
//! stock at that moment). While the marker holds, the milestone is skipped
//! by the draw like a cooled one (`waiting_keys`, read by
//! `goals::draw_goal_origin_held`), so the next drawable milestone (level,
//! production) is worked before any market answer. The marker lifts when
//! the bot holds more of a marked item than at the marker (the piece is in
//! hand: the equip goal is drawn and wears it) or when no buy of the marked
//! items is parked any more (the bid left the book: the equip goal posts
//! it again). The state is read from the life, so a persisted life is
//! covered at its next set-aside, no migration.
//! Pure: the life and the held counts only.

use crate::ambition::{drawable, milestone_cool_key, Target};
use crate::model::Life;

/// History outcome (node `goal`) of the marker.
pub const EQUIP_WAIT_TAG: &str = "equip_wait:";

/// True when `id` is a drawable Equip milestone of the life's ambition.
pub fn is_equip_milestone(life: &Life, id: &str) -> bool {
    life.ambition.as_ref().is_some_and(|held| held.milestones.iter().any(|stone| stone.id == id && drawable(stone) && matches!(stone.target, Target::Equip { .. })))
}

/// True when the ambition has another drawable milestone that is not an
/// Equip one, so the set-aside equip milestone leaves the bot something
/// to work.
pub fn has_other_work(life: &Life, id: &str) -> bool {
    life.ambition.as_ref().is_some_and(|held| held.milestones.iter().any(|stone| stone.id != id && drawable(stone) && !matches!(stone.target, Target::Equip { .. })))
}

/// The marker for `id`, with the stock of the parked buys' items
/// (`held_of`); `None` without a parked buy.
pub fn wait_entry(life: &Life, id: &str, held_of: &dyn Fn(&str) -> i64) -> Option<String> {
    let items = crate::ambition_reserve::parked_buy_items(life);
    if items.is_empty() {
        return None;
    }
    let pairs: Vec<String> = items.iter().map(|item| format!("{item}={}", held_of(item).max(0))).collect();
    Some(format!("{EQUIP_WAIT_TAG}{id}|{}", pairs.join(",")))
}

/// Cooldown keys (`milestone_cool_key`) of the Equip milestones that wait
/// on their buy now (module doc): the draw skips them.
pub fn waiting_keys(life: &Life, held_of: &dyn Fn(&str) -> i64) -> Vec<String> {
    let Some(held) = life.ambition.as_ref() else { return Vec::new() };
    let parked = crate::ambition_reserve::parked_buy_items(life);
    let mut seen: Vec<&str> = Vec::new();
    let mut keys = Vec::new();
    for entry in life.history.iter().rev().filter(|entry| entry.node == "goal") {
        let Some(rest) = entry.outcome.strip_prefix(EQUIP_WAIT_TAG) else { continue };
        let Some((id, pairs)) = rest.split_once('|') else { continue };
        if seen.contains(&id) {
            continue;
        }
        seen.push(id);
        if !is_equip_milestone(life, id) {
            continue;
        }
        let stock: Vec<(&str, i64)> = pairs.split(',').filter_map(|pair| pair.split_once('=').and_then(|(item, units)| Some((item, units.parse::<i64>().ok()?)))).collect();
        let gained = stock.iter().any(|(item, before)| held_of(item) > *before);
        let still_parked = stock.iter().any(|(item, _)| parked.iter().any(|posted| posted == item));
        if !gained && still_parked {
            keys.push(milestone_cool_key(&held.kind, id));
        }
    }
    keys
}

#[cfg(test)]
#[path = "equip_buy_wait_tests.rs"]
mod tests;

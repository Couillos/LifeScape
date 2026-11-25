//! What a set-aside ambition milestone waits for is its own (user rule
//! 2026-11-24, « c'est évident que si une ambition nécessite des
//! ressources le bot les utilise »; ambition before market).
//!
//! Live 2026-11-24 (nathan_t, owen_wood: smithing 85, milestone « 73 rune
//! axes » needs smithing 86): the milestone waited on a steel bar buy, was
//! set aside for a market answer (`brain_wait_answer`), and the answer
//! asked 63 steel bars. The parked buy filled into the bank: the answer's
//! obtain counted those bars as its own product (« holds 99 steel_bar,
//! done without launch »), the market took them, and the next draws
//! answered more steel lots while the climb 85 -> 86 never got its bars.
//!
//! Rule: when the milestone is set aside, the stock of each item its
//! parked buys wait for is written (`wait_held:<item>=<units>,..`, the
//! units held at that moment). While the answer runs, any held unit above
//! that stock came from the buy (or from the answer making the very item
//! the milestone needs): it is the milestone's. The brain then closes the
//! answer at its next safe point (never mid-node: a running node ends its
//! own budget) and draws the milestone, skipping every market answer
//! until then (`brain_succession::draw_next_with`).
//! Pure: the life and the held counts only.

use crate::model::{HistoryEntry, Life, NodeKind, NodeStatus};

/// History outcome (node `goal`) written when the milestone is set aside:
/// `wait_held:<item>=<units>,<item>=<units>`.
pub const RESERVE_TAG: &str = "wait_held:";

/// Items of the buys really posted on the book (`market:` method parked
/// `awaiting_fill`, `abandon_goal_work` spares them), without repeats.
pub fn parked_buy_items(life: &Life) -> Vec<String> {
    let mut items: Vec<String> = Vec::new();
    for node in &life.nodes {
        let NodeKind::ObtainItems { item, .. } = &node.kind else { continue };
        let posted = node.status == NodeStatus::Ready
            && node.method.as_deref().is_some_and(|method| method.starts_with("market:"))
            && life.history.iter().rev().find(|entry| entry.node == node.id).is_some_and(|entry| entry.outcome == "awaiting_fill");
        if posted && !items.contains(item) {
            items.push(item.clone());
        }
    }
    items
}

/// The history entry that reserves the parked buys' items to the
/// milestone, with the units held now (`held_of`); `None` without a
/// parked buy.
pub fn reserve_entry(life: &Life, held_of: &dyn Fn(&str) -> i64) -> Option<String> {
    let items = parked_buy_items(life);
    if items.is_empty() {
        return None;
    }
    let pairs: Vec<String> = items.iter().map(|item| format!("{item}={}", held_of(item).max(0))).collect();
    Some(format!("{RESERVE_TAG}{}", pairs.join(",")))
}

/// The stock written at the latest set-aside, while its answer is the
/// current goal (`bid_trade::drawn_while_waiting`); empty otherwise.
pub fn reserved_stock(history: &[HistoryEntry]) -> Vec<(String, i64)> {
    if !crate::bid_trade::drawn_while_waiting(history) {
        return Vec::new();
    }
    let Some(entry) = history.iter().rev().find(|entry| entry.node == "goal" && entry.outcome.starts_with(RESERVE_TAG)) else { return Vec::new() };
    entry.outcome[RESERVE_TAG.len()..]
        .split(',')
        .filter_map(|pair| {
            let (item, units) = pair.split_once('=')?;
            Some((item.to_string(), units.parse::<i64>().ok()?))
        })
        .collect()
}

/// The first reserved item the bot now holds above its stock at the
/// set-aside, with the units gained: the milestone's resource is in hand.
/// Only while an ambition milestone is still open to draw.
pub fn resource_in_hand(life: &Life, held_of: &dyn Fn(&str) -> i64) -> Option<(String, i64)> {
    let open = life.ambition.as_ref().is_some_and(|ambition| ambition.milestones.iter().any(crate::ambition::drawable));
    if !open {
        return None;
    }
    reserved_stock(&life.history).into_iter().find_map(|(item, before)| {
        let gained = held_of(&item) - before;
        (gained > 0).then_some((item, gained))
    })
}

#[cfg(test)]
#[path = "ambition_reserve_tests.rs"]
mod tests;

//! Owned-gear helpers of the gear plan (split from `gear_plan`): what the
//! bot keeps, its spare copies and the owned piece worth wearing.

use lifescape_gamedata::equipment::Wearable;
use lifescape_gamedata::gear::{score, wieldable, Style, SHIELD, WEAPON};

use crate::gear_plan::{is_tool, PLAN_SLOTS};
use crate::gear_weapon::best_set;

/// Owned wearables the bot keeps (never listed for sale): for every
/// style and slot, the best piece it may wear now and any better one it
/// cannot wear yet. Lower pieces are surplus once a better one is owned.
/// The melee weapon is the combat model's pick (`gear_weapon`: speed,
/// foe, pressed style), not the flat score: a rune mace the bot wears
/// is never surplus under a battleaxe the flat score liked better.
pub fn kept_gear(levels: &[(&str, i64)], quests_done: &[&str], owned: &[String]) -> Vec<String> {
    let entries: Vec<Wearable> = owned.iter().filter(|name| !is_tool(name)).filter_map(|name| lifescape_gamedata::equipment::by_name(name)).collect();
    let mut keep = Vec::new();
    let wearable_now: Vec<Wearable> = entries.iter().filter(|entry| wieldable(entry, levels, quests_done)).cloned().collect();
    let melee_weapon = best_set(Style::Melee, levels, &wearable_now).ranked.first().map(|top| top.piece.clone());
    for style in [Style::Melee, Style::Ranged, Style::Magic] {
        for wearpos in PLAN_SLOTS {
            if style == Style::Melee && wearpos == WEAPON {
                if let Some(top) = &melee_weapon {
                    let flat = score(top, style);
                    keep.push(top.name.clone());
                    // A better weapon it cannot wield yet stays too.
                    keep.extend(entries.iter().filter(|entry| entry.wearpos == WEAPON && !wieldable(entry, levels, quests_done) && score(entry, style) >= flat).map(|entry| entry.name.clone()));
                    continue;
                }
            }
            let best_now = entries.iter().filter(|entry| entry.wearpos == wearpos && wieldable(entry, levels, quests_done)).map(|entry| score(entry, style)).max();
            for entry in entries.iter().filter(|entry| entry.wearpos == wearpos) {
                let value = score(entry, style);
                if value > 0 && best_now.is_none_or(|best| value >= best) {
                    keep.push(entry.name.clone());
                }
            }
        }
    }
    keep.sort();
    keep.dedup();
    keep
}

/// Spare copies of kept or worn wearables (2026-11-14, live frank_lane:
/// a worn bronze med helm protected all 88 looted copies in the bank).
/// One unworn copy of each stays (a replacement after a death), the
/// rest is surplus `(name, qty)`; a name the plan keeps whole (`keep`:
/// graph obtains, quest items) is not touched.
pub fn spare_gear_units(stacks: &[(String, i64)], gear: &[String], keep: &[String]) -> Vec<(String, i64)> {
    stacks
        .iter()
        .filter(|(name, qty)| *qty > 1 && gear.contains(name) && !keep.contains(name))
        .map(|(name, qty)| (name.clone(), qty - 1))
        .collect()
}

/// An owned piece the bot may wear that beats what it wears in that slot
/// for `style`: bought or delivered, not worn yet.
pub fn unworn_upgrade(style: Style, levels: &[(&str, i64)], quests_done: &[&str], owned: &[String], worn: &[String]) -> Option<String> {
    let worn_entries: Vec<Wearable> = worn.iter().filter_map(|name| lifescape_gamedata::equipment::by_name(name)).collect();
    if style == Style::Melee {
        if let Some(weapon) = unworn_weapon(levels, quests_done, owned, &worn_entries) {
            return Some(weapon);
        }
    }
    let mut best: Option<(usize, i64, String)> = None;
    for name in owned.iter().filter(|name| !worn.contains(name) && !is_tool(name)) {
        let Some(entry) = lifescape_gamedata::equipment::by_name(name) else { continue };
        let Some(priority) = PLAN_SLOTS.iter().position(|slot| *slot == entry.wearpos) else { continue };
        if (style == Style::Ranged && entry.wearpos == SHIELD) || !wieldable(&entry, levels, quests_done) {
            continue;
        }
        if entry.wearpos == WEAPON && style != Style::Ranged && entry.wearpos2 == SHIELD {
            continue;
        }
        // The melee weapon is `unworn_weapon`'s (combat model).
        if entry.wearpos == WEAPON && style == Style::Melee {
            continue;
        }
        let value = score(&entry, style);
        // A worn woodcutting axe or pickaxe is a tool, not the weapon
        // (live 2026-11-14, leo_king swinging a steel axe, a mace owned).
        let current = worn_entries.iter().filter(|worn| worn.wearpos == entry.wearpos && !is_tool(&worn.name)).map(|worn| score(worn, style)).max().unwrap_or(0);
        if value > current.max(0) && best.as_ref().is_none_or(|(at, gain, _)| priority < *at || (priority == *at && value - current > *gain)) {
            best = Some((priority, value - current, name.clone()));
        }
    }
    best.map(|(_, _, name)| name)
}

/// The melee weapon to put on: the combat model's pick among the owned
/// weapons the bot may wield (`gear_weapon::best_set`), when it is not
/// the one in hand and beats it (a worn tool never counts: the
/// ranking leaves tools out). `None`: already holding the best.
fn unworn_weapon(levels: &[(&str, i64)], quests_done: &[&str], owned: &[String], worn_entries: &[Wearable]) -> Option<String> {
    let wearable: Vec<Wearable> = owned.iter().filter(|name| !is_tool(name)).filter_map(|name| lifescape_gamedata::equipment::by_name(name)).filter(|entry| wieldable(entry, levels, quests_done)).collect();
    let ranked = best_set(Style::Melee, levels, &wearable).ranked;
    let top = ranked.first()?;
    let held = worn_entries.iter().find(|entry| entry.wearpos == WEAPON && !is_tool(&entry.name));
    match held {
        Some(held) if held.name == top.piece.name => None,
        // Held and ranked: only a strictly better worth swaps (no flip-flop on a tie).
        Some(held) => match ranked.iter().find(|row| row.piece.name == held.name) {
            Some(row) if top.worth <= row.worth + 1e-9 => None,
            _ => Some(top.piece.name.clone()),
        },
        None => Some(top.piece.name.clone()),
    }
}

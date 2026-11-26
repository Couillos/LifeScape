//! The melee weapon ranking, ONE for every consumer (user 2026-11-26:
//! « il faut prendre en compte le dps de l'arme et si elle est adaptée
//! au monstre qu'on va buter et au style de combat sélectionné »): the
//! buy plan's baseline (`gear_choice::worn_set`), the brain's « wear the
//! best owned » step (`gear_keep::unworn_upgrade`, `kept_gear`) and the
//! script's equip (`kit::gear::gear_plan`) all call `rank_weapons`.
//!
//! A weapon is worth what the exchange model says (`Frame::worth`,
//! `gamedata::melee_math::estimate`) against the foes the bot fights or
//! climbs toward: its swing speed (`attackrate`: battleaxe 6, mace 5,
//! scimitar 4 ticks), the foe's stab/slash/crush defence for the damage
//! type of the button the bot presses (`gamedata::melee_style`: controlled
//! when the category offers it, else the weakest skill) and that button's
//! invisible boost. No hand-written category weight.
//!
//! The foes depend on what is worn (the ladder rates the fighter), so the
//! frame is built from the flat best set (`flat_set`), then the weapons
//! compete inside it. One-handers rank first (a shield fills the off
//! hand); a two-hander only when no one-hander is owned. Tools (axes,
//! pickaxes) are never ranked. Ranged and magic keep the flat score.

use lifescape_gamedata::equipment::Wearable;
use lifescape_gamedata::gear::{score, Style, SHIELD, WEAPON};

use crate::gear_plan::{is_tool, PLAN_SLOTS};
use crate::gear_target::{Frame, Target};

/// One ranked weapon and what it is worth against the frame's foes.
#[derive(Debug, Clone)]
pub struct Ranked {
    pub piece: Wearable,
    pub worth: f64,
}

/// Foe used when the ladder rates nothing (no camp known yet): the hill
/// giant, the F2P mid-level melee target.
const FALLBACK_FOE: &str = "giant";

/// The best piece per planned slot by the flat style score (the weapon
/// slot included: a provisional pick, `best_set` replaces it for melee).
pub fn flat_set(style: Style, owned: &[Wearable]) -> Vec<Wearable> {
    let mut best: Vec<(i64, Wearable)> = Vec::new();
    for entry in owned.iter().filter(|entry| !is_tool(&entry.name) && PLAN_SLOTS.contains(&entry.wearpos)) {
        let value = score(entry, style);
        if value <= 0 {
            continue;
        }
        match best.iter_mut().find(|(_, held)| held.wearpos == entry.wearpos) {
            Some(slot) if slot.0 >= value => {}
            Some(slot) => *slot = (value, entry.clone()),
            None => best.push((value, entry.clone())),
        }
    }
    best.into_iter().map(|(_, entry)| entry).collect()
}

/// `base` with `piece` in its slot (a two-hander empties the shield).
pub fn swapped(base: &[Wearable], piece: &Wearable) -> Vec<Wearable> {
    let frees_shield = piece.wearpos == WEAPON && piece.wearpos2 == SHIELD;
    let mut out: Vec<Wearable> = base.iter().filter(|held| held.wearpos != piece.wearpos && !(frees_shield && held.wearpos == SHIELD)).cloned().collect();
    out.push(piece.clone());
    out
}

/// A melee frame for a bot at `levels` wearing `worn`: the ladder's
/// foes, the hill giant when it rates none.
pub fn melee_frame(levels: &[(&str, i64)], worn: &[Wearable]) -> Frame {
    let frame = Frame::for_bot(Style::Melee, levels, worn);
    if frame.has_targets() {
        return frame;
    }
    let foes = lifescape_gamedata::npc_combat::by_name(FALLBACK_FOE).map(|npc| vec![Target { npc, weight: 1.0 }]).unwrap_or_default();
    frame.with_targets(foes)
}

/// Weapons a melee run may swing: not a tool, not a bow or staff
/// (flat score above 0); one-handers only while any is owned.
fn eligible(weapons: &[Wearable]) -> Vec<&Wearable> {
    let swingable: Vec<&Wearable> = weapons.iter().filter(|piece| piece.wearpos == WEAPON && !is_tool(&piece.name) && score(piece, Style::Melee) > 0).collect();
    let one_handed: Vec<&Wearable> = swingable.iter().copied().filter(|piece| piece.wearpos2 != SHIELD).collect();
    if one_handed.is_empty() {
        swingable
    } else {
        one_handed
    }
}

/// Price used to break exact ties: the cheaper kit is the one to risk.
fn price(name: &str) -> i64 {
    lifescape_gamedata::objs_by_name(name).first().map_or(i64::MAX, |entry| entry.price)
}

/// `weapons` (any wearable, others ignored) ranked best first against
/// `frame` with the rest of the set `base` worn.
pub fn rank_weapons(frame: &Frame, base: &[Wearable], weapons: &[Wearable]) -> Vec<Ranked> {
    let mut ranked: Vec<Ranked> = eligible(weapons).into_iter().map(|piece| Ranked { piece: piece.clone(), worth: frame.worth(&swapped(base, piece)) }).collect();
    ranked.sort_by(|left, right| {
        right.worth.total_cmp(&left.worth).then_with(|| price(&left.piece.name).cmp(&price(&right.piece.name))).then_with(|| left.piece.name.cmp(&right.piece.name))
    });
    ranked
}

/// Everything a consumer needs from one owned list: the frame, the
/// ranked weapons and the worn set with the ranked weapon in hand
/// (melee; other styles: the flat set, no ranking).
pub struct WornPick {
    pub frame: Frame,
    pub ranked: Vec<Ranked>,
    pub set: Vec<Wearable>,
}

/// The set a bot wears from `owned` (already filtered to what it may
/// wear), by the ranking for melee, by the flat score otherwise.
pub fn best_set(style: Style, levels: &[(&str, i64)], owned: &[Wearable]) -> WornPick {
    let flat = flat_set(style, owned);
    if style != Style::Melee {
        return WornPick { frame: Frame::for_bot(style, levels, &flat), ranked: Vec::new(), set: flat };
    }
    let frame = melee_frame(levels, &flat);
    let ranked = rank_weapons(&frame, &flat, owned);
    let set = match ranked.first() {
        Some(top) => swapped(&flat, &top.piece),
        None => flat.into_iter().filter(|piece| piece.wearpos != WEAPON).collect(),
    };
    WornPick { frame, ranked, set }
}

#[cfg(test)]
#[path = "gear_weapon_tests.rs"]
mod tests;

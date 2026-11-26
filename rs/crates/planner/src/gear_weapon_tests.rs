//! The melee weapon ranking (user 2026-11-26: the weapon's speed, its fit
//! to the foe and the selected style): one ranking for the buy plan, the
//! brain's wear step and the equip script.

use lifescape_gamedata::equipment::{by_name, Wearable};
use lifescape_gamedata::gear::{Style, WEAPON};
use lifescape_gamedata::melee_math::estimate;
use lifescape_gamedata::npc_combat::{by_name as npc, NpcCombat};

use crate::gear_choice::{plan_for_frame, plan_gear_from, Inputs};
use crate::gear_target::{Frame, Target};
use crate::gear_weapon::{best_set, flat_set, rank_weapons, swapped};

fn gear(names: &[&str]) -> Vec<Wearable> {
    names.iter().map(|name| by_name(name).unwrap_or_else(|| panic!("{name}"))).collect()
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|name| name.to_string()).collect()
}

/// kevin_ellis, live 2026-11-26: attack 80, strength 80 (defence and
/// hitpoints approximated at 75 and 80).
const KEVIN: [(&str, i64); 4] = [("attack", 80), ("strength", 80), ("defence", 75), ("hitpoints", 80)];

/// His armour: what the buy plan leaves him wearing with the weapons.
const KIT: [&str; 5] = ["rune_full_helm", "rune_platelegs", "rune_kiteshield", "amulet_of_strength", "adamant_platebody"];

fn frame_against(levels: &[(&str, i64)], foe: NpcCombat) -> Frame {
    Frame::new(Style::Melee, levels, &[]).with_targets(vec![Target { npc: foe, weight: 1.0 }])
}

/// Combat xp per tick and kill ticks of `weapon` (plus `KIT`) against `foe`.
fn dps_line(levels: &[(&str, i64)], weapon: &str, foe: &NpcCombat) -> (f64, f64) {
    let frame = frame_against(levels, *foe);
    let mut set = gear(&KIT);
    set = swapped(&set, &by_name(weapon).expect("weapon"));
    let found = estimate(&frame.fighter(&set), foe, 0.0).expect("estimate");
    (found.xp_per_tick, found.kill_ticks)
}

/// The attack speed comes from the game data (`attackrate` of the server
/// configs), not from a constant: battleaxe 6, mace and longsword 5,
/// two-hander 7, scimitar 4 (the param's default).
#[test]
fn the_attack_speed_is_read_from_the_data() {
    let rate = |name: &str| by_name(name).unwrap_or_else(|| panic!("{name}")).attackrate;
    assert_eq!(rate("adamant_battleaxe"), 6);
    assert_eq!(rate("rune_mace"), 5);
    assert_eq!(rate("rune_longsword"), 5);
    assert_eq!(rate("rune_2h_sword"), 7);
    assert_eq!(rate("rune_scimitar"), 4);
    assert_eq!(rate("iron_dagger"), 4);
}

/// kevin_ellis owns a rune mace and an adamant battleaxe and fights hill
/// giants: the simulator ranks them with the speed (6 ticks against 5),
/// the pressed style (his weakest skill, strength: a battleaxe slashes on
/// the aggressive button, a mace crushes) and the giant's defences. The
/// assertion is what the model says; the numbers are printed.
#[test]
fn kevin_ellis_ranks_the_mace_against_the_battleaxe_by_the_model() {
    let giant = npc("giant").expect("hill giant");
    let owned: Vec<Wearable> = gear(&["rune_mace", "adamant_battleaxe", "rune_full_helm", "rune_platelegs", "rune_kiteshield", "amulet_of_strength", "adamant_platebody"]);
    let frame = frame_against(&KEVIN, giant);
    let base = flat_set(Style::Melee, &owned);
    let ranked = rank_weapons(&frame, &base, &owned);
    for name in ["rune_mace", "adamant_battleaxe"] {
        let (xp, kill) = dps_line(&KEVIN, name, &giant);
        println!("kevin vs hill giant: {name}: {xp:.3} xp/tick, kill {kill:.1} ticks, worth {:.3}", ranked.iter().find(|row| row.piece.name == name).map_or(0.0, |row| row.worth));
    }
    let (mace_xp, mace_kill) = dps_line(&KEVIN, "rune_mace", &giant);
    let (axe_xp, axe_kill) = dps_line(&KEVIN, "adamant_battleaxe", &giant);
    assert_eq!(ranked.len(), 2, "two weapons ranked, no tool");
    // The model: 1.601 xp/tick (kill 27.4 ticks) for the mace against
    // 1.550 (30.3 ticks) for the battleaxe: the mace is first.
    assert!(mace_xp > axe_xp && mace_kill < axe_kill, "mace {mace_xp}/{mace_kill} vs battleaxe {axe_xp}/{axe_kill}");
    assert_eq!(ranked[0].piece.name, "rune_mace", "he does not keep the battleaxe");
    // The old flat score: 49-ish for the battleaxe against the mace.
    let flat = |name: &str| lifescape_gamedata::gear::score(&by_name(name).expect("weapon"), Style::Melee);
    assert!(flat("adamant_battleaxe") > flat("rune_mace"), "the flat score liked the battleaxe: {} vs {}", flat("adamant_battleaxe"), flat("rune_mace"));
}

/// A foe weak to crush against one weak to slash changes the pick (the
/// same two weapons, only the foe's defences differ).
#[test]
fn the_foes_weakness_changes_the_pick() {
    let base = npc("giant").expect("giant");
    // Sword (stab on every button) against battleaxe (slash on every
    // button but none controlled): the pick follows the weakness.
    let owned: Vec<Wearable> = gear(&["adamant_sword", "adamant_battleaxe", "rune_full_helm", "rune_platelegs"]);
    let flat = flat_set(Style::Melee, &owned);
    let pick = |defence_bonus: [i64; 3]| {
        let foe = NpcCombat { defence_bonus, ..base };
        let ranked = rank_weapons(&frame_against(&KEVIN, foe), &flat, &owned);
        println!("foe defences {defence_bonus:?}: {:?}", ranked.iter().map(|row| (row.piece.name.as_str(), (row.worth * 1000.0).round() / 1000.0)).collect::<Vec<_>>());
        ranked[0].piece.name.clone()
    };
    let stab_weak = pick([-60, 200, 200]);
    let slash_weak = pick([200, -60, 200]);
    assert_eq!(stab_weak, "adamant_sword", "a foe weak to stab takes the stabbing weapon");
    assert_eq!(slash_weak, "adamant_battleaxe", "a foe weak to slash takes the slashing weapon");
}

/// The pressed button decides the damage type: a bot whose weakest skill
/// is attack presses accurate, strength presses aggressive; both ride
/// different invisible boosts (+3 attack, +3 strength).
#[test]
fn the_selected_style_changes_the_rolls() {
    let giant = npc("giant").expect("giant");
    let hammer = gear(&["rune_warhammer"]);
    let fighter = |levels: &[(&str, i64)]| frame_against(levels, giant).fighter(&hammer);
    let accurate = fighter(&[("attack", 70), ("strength", 80), ("defence", 80), ("hitpoints", 80)]);
    let aggressive = fighter(&[("attack", 80), ("strength", 70), ("defence", 80), ("hitpoints", 80)]);
    assert_eq!(accurate.style_bonus, [3, 0, 0], "weakest attack: accurate");
    assert_eq!(aggressive.style_bonus, [0, 3, 0], "weakest strength: aggressive");
    assert_eq!(accurate.attack_ticks, 6.0, "the warhammer swings every 6 ticks");
    assert_eq!(accurate.damage_type, Some(2), "a hammer crushes");
    // A mace (spiked) offers controlled: the pressed button stabs, +1 on all.
    let mace = frame_against(&KEVIN, giant).fighter(&gear(&["rune_mace"]));
    assert_eq!((mace.style_bonus, mace.damage_type, mace.attack_ticks), ([1, 1, 1], Some(0), 5.0), "controlled mace: stab");
}

/// A bot with no melee weapon owned has none to rank; a tool is no weapon.
#[test]
fn tools_and_bows_are_never_ranked() {
    let owned = gear(&["rune_axe", "rune_pickaxe", "shortbow"]);
    let flat = flat_set(Style::Melee, &owned);
    assert!(rank_weapons(&frame_against(&KEVIN, npc("giant").expect("giant")), &flat, &owned).is_empty());
}

/// Plan/script consistency: the weapon the buy plan recommends is the one
/// the equip ranking puts first once it is owned.
#[test]
fn the_weapon_the_plan_buys_is_the_one_the_ranking_wears() {
    let owned = names(&["rune_mace", "adamant_battleaxe", "rune_full_helm", "rune_platelegs", "rune_kiteshield", "amulet_of_strength", "adamant_platebody"]);
    let price = |item: &str| lifescape_gamedata::objs_by_name(item).into_iter().next().map_or(1, |obj| obj.alch_high).max(1);
    let weapons = ["rune_scimitar", "rune_longsword", "rune_battleaxe", "adamant_scimitar", "rune_mace", "adamant_battleaxe", "rune_warhammer"];
    let allowed = |item: &str| weapons.contains(&item) || !by_name(item).is_some_and(|entry| entry.wearpos == WEAPON);
    let inputs = Inputs { style: Style::Melee, levels: &KEVIN, quests_done: &[], owned: &owned, price_of: &price, allowed: &allowed };
    let wants = plan_gear_from(Style::Melee, &KEVIN, &[], &owned, 50_000_000, &price, &allowed);
    let want = wants.iter().find(|want| want.wearpos == WEAPON).map(|want| want.item.clone());
    println!("plan wants {want:?}; inputs ok {}", inputs.owned.len());
    let Some(item) = want else {
        panic!("a rich kevin wants a weapon beyond mace and battleaxe: {wants:?}");
    };
    let mut after = owned.clone();
    after.push(item.clone());
    let wearable: Vec<Wearable> = after.iter().filter_map(|name| by_name(name)).collect();
    let pick = best_set(Style::Melee, &KEVIN, &wearable);
    assert_eq!(pick.ranked.first().map(|row| row.piece.name.clone()), Some(item), "ranking: {:?}", pick.ranked.iter().map(|row| (&row.piece.name, row.worth)).collect::<Vec<_>>());
    // And the brain's wear step agrees with the ranking on the owned set.
    let top = crate::gear_keep::unworn_upgrade(Style::Melee, &KEVIN, &[], &after, &names(&["adamant_battleaxe"]));
    assert_eq!(top, pick.ranked.first().map(|row| row.piece.name.clone()));
    let _ = plan_for_frame;
}

/// Existing state: a bot wearing the battleaxe with a mace owned is told
/// to wear the mace when the model says so, with no manual edit; wearing
/// the model's pick already, it is left alone.
#[test]
fn a_worn_battleaxe_is_replaced_when_the_model_prefers_another_weapon() {
    let owned = names(&["rune_mace", "adamant_battleaxe", "rune_full_helm", "rune_platelegs", "rune_kiteshield", "amulet_of_strength", "adamant_platebody"]);
    let wearable: Vec<Wearable> = owned.iter().filter_map(|name| by_name(name)).collect();
    let best = best_set(Style::Melee, &KEVIN, &wearable).ranked.first().map(|row| row.piece.name.clone()).expect("a weapon");
    let other = if best == "rune_mace" { "adamant_battleaxe" } else { "rune_mace" };
    let worn_other = [other.to_string()];
    let mut worn_best = names(&["rune_full_helm", "rune_platelegs", "rune_kiteshield", "amulet_of_strength", "adamant_platebody"]);
    worn_best.push(best.clone());
    assert_eq!(crate::gear_keep::unworn_upgrade(Style::Melee, &KEVIN, &[], &owned, &worn_other), Some(best.clone()), "swaps to the model's pick");
    assert_eq!(crate::gear_keep::unworn_upgrade(Style::Melee, &KEVIN, &[], &owned, &worn_best), None, "already the pick");
    assert!(crate::gear_keep::kept_gear(&KEVIN, &[], &owned).contains(&best), "the pick is never surplus");
}

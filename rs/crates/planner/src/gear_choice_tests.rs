//! Combat-model gear choice (user 2026-11-25): pieces ranked by what they
//! do against the foe, a bid ceiling that is only the wallet share.

use lifescape_gamedata::equipment::{by_name, Wearable};
use lifescape_gamedata::gear::{Style, BODY, WEAPON};
use lifescape_gamedata::npc_combat::by_name as npc;

use crate::gear_choice::{plan_for_frame, plan_gear_from, Inputs};
use crate::gear_target::{Frame, Target};

fn alch_price(item: &str) -> i64 {
    lifescape_gamedata::objs_by_name(item).into_iter().next().map(|obj| obj.alch_high).unwrap_or(1).max(1)
}

const FIGHTER: [(&str, i64); 4] = [("attack", 40), ("defence", 40), ("strength", 40), ("hitpoints", 40)];

fn gear(names: &[&str]) -> Vec<Wearable> {
    names.iter().map(|name| by_name(name).unwrap_or_else(|| panic!("{name}"))).collect()
}

fn frame_against(foe: &str) -> Frame {
    Frame::new(Style::Melee, &FIGHTER, &[]).with_targets(vec![Target { npc: npc(foe).expect("npc"), weight: 1.0 }])
}

/// The weapon follows the foe's defences (same tier, so only the attack
/// type differs): a foe weak to stab gets the sword, a foe weak to slash
/// the battleaxe (its aggressive and defensive buttons slash), and the
/// pick moves with the foe.
#[test]
fn the_weapon_follows_the_foes_weakness() {
    let base = npc("skeleton_unarmed").expect("skeleton");
    let tier = ["adamant_battleaxe", "adamant_sword"];
    let owned: Vec<String> = vec![];
    let allowed = |item: &str| tier.contains(&item);
    let inputs = Inputs { style: Style::Melee, levels: &FIGHTER, quests_done: &[], owned: &owned, price_of: &alch_price, allowed: &allowed };
    let weapon_against = |defence_bonus: [i64; 3]| {
        let foe = lifescape_gamedata::npc_combat::NpcCombat { defence_bonus, ..base };
        let frame = Frame::new(Style::Melee, &FIGHTER, &[]).with_targets(vec![Target { npc: foe, weight: 1.0 }]);
        let wants = plan_for_frame(&inputs, &frame, 1_000_000);
        wants.iter().find(|want| want.wearpos == WEAPON).expect("a weapon is wanted").item.clone()
    };
    assert_eq!(weapon_against([-60, 150, 150]), "adamant_sword", "a stabbing sword against a foe weak to stab");
    assert_eq!(weapon_against([150, -60, 150]), "adamant_battleaxe", "a slashing battleaxe against a foe weak to slash");
}

/// A body with more defence is wanted for the damage it spares, even
/// though it adds no strength.
#[test]
fn more_defence_is_wanted_when_it_lowers_the_damage_taken() {
    let frame = Frame::new(Style::Melee, &[("attack", 60), ("defence", 60), ("strength", 60), ("hitpoints", 60)], &[]).with_targets(vec![Target { npc: npc("giant").expect("giant"), weight: 1.0 }]);
    let bare = frame.worth(&gear(&["rune_scimitar"]));
    let armoured = frame.worth(&gear(&["rune_scimitar", "adamant_platebody"]));
    assert_eq!(by_name("adamant_platebody").map(|entry| entry.strength), Some(0), "no strength on the plate");
    assert!(armoured > bare, "armoured {armoured} vs bare {bare}");
    let owned = vec!["rune_scimitar".to_string()];
    let levels = [("attack", 60), ("defence", 60), ("strength", 60), ("hitpoints", 60)];
    let inputs = Inputs { style: Style::Melee, levels: &levels, quests_done: &[], owned: &owned, price_of: &alch_price, allowed: &|_| true };
    let wants = plan_for_frame(&inputs, &frame, 5_000_000);
    assert!(wants.iter().any(|want| want.wearpos == BODY), "a body is wanted: {wants:?}");
}

/// A poor earner with a big wallet bids on rune and adamant up to its
/// budget share: no income-based cap.
#[test]
fn a_big_wallet_bids_its_budget_share_whatever_the_income() {
    let levels = [("attack", 60), ("defence", 60), ("strength", 60), ("hitpoints", 60)];
    let owned = vec!["bronze_med_helm".to_string(), "iron_dagger".to_string()];
    let budget = 2_000_000;
    let wants = plan_gear_from(Style::Melee, &levels, &[], &owned, budget, &alch_price, &|_| true);
    assert!(wants.iter().any(|want| want.item.starts_with("rune_") || want.item.starts_with("adamant_")), "{wants:?}");
    let total: i64 = wants.iter().map(|want| want.ceiling).sum();
    assert!(total > 100_000 && total <= budget, "ceilings share the budget: {total}");
    assert!(wants.iter().all(|want| want.ceiling >= want.expected));
}

/// The foes come from the melee ladder (the camp picker): a level-40
/// fighter has a foe it works and the one it climbs toward; a ranger's
/// frame values a better bow, a mage's staff.
#[test]
fn the_frame_finds_its_foes_and_rates_every_style() {
    let frame = Frame::for_bot(Style::Melee, &FIGHTER, &gear(&["iron_scimitar"]));
    assert!(frame.has_targets(), "the ladder rates some rung for a level-40 fighter");
    assert!(frame.targets().iter().all(|target| target.weight > 0.0));
    let levels = [("attack", 40), ("defence", 40), ("strength", 40), ("hitpoints", 40), ("ranged", 50), ("magic", 50)];
    let ranger = Frame::for_bot(Style::Ranged, &levels, &[]);
    assert!(ranger.worth(&gear(&["yew_shortbow"])) > ranger.worth(&gear(&["shortbow"])), "a better bow shoots faster kills");
    let mage = Frame::for_bot(Style::Magic, &levels, &[]);
    assert!(mage.worth(&gear(&["staff_of_fire"])) >= mage.worth(&gear(&["staff_of_air"])), "a staff never lowers the cast");
}

/// Armour counts at a camp the bot regenerates through (live 2026-11-25:
/// net of regen, cows cost nothing and only weapons were wanted): the
/// damage it spares is gross, so a platebody is still worth something.
#[test]
fn armour_counts_where_regeneration_outpaces_the_damage() {
    let frame = frame_against("cow");
    let bare = frame.worth(&gear(&["adamant_scimitar"]));
    let armoured = frame.worth(&gear(&["adamant_scimitar", "adamant_platebody"]));
    assert!(armoured > bare, "armoured {armoured} vs bare {bare}");
}

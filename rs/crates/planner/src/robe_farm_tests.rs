//! Mage robes (live 2026-11-28: four open bids for `black_robe`, nobody
//! sells): their only F2P drop tables are casters' (dark wizards, the
//! Wizards' Tower wizards), which the melee ladder never rates, so
//! `farm:<robe>` had no spot and the leg was dropped.

use lifescape_gamedata::combat_spots::{drop_spots, positions};
use lifescape_gamedata::drops::drops_for_obj;

fn spot(item: &str) -> Option<String> {
    crate::mapping::spot_for_drop(item)
}

#[test]
fn every_robe_piece_has_a_drop_way_at_a_catalogue_spot() {
    for (item, npc, camp) in [
        ("black_robe", "young_dark_wizard", "dark_wizards"),
        ("black_robe", "bearded_dark_wizard", "dark_wizards"),
        ("blackwizhat", "young_dark_wizard", "dark_wizards"),
        ("wizards_robe", "wizard", "wizards"),
        ("bluewizhat", "wizard", "wizards"),
    ] {
        let obj = lifescape_gamedata::objs_by_name(item).into_iter().next().unwrap_or_else(|| panic!("{item} exists"));
        assert!(drops_for_obj(obj.obj_id).iter().any(|drop| drop.npc == npc && drop.rate > 0.0), "{npc} drops {item}");
        let spots: Vec<&str> = drop_spots(item).iter().map(|entry| entry.key).collect();
        assert!(spots.contains(&camp), "{item}: {camp} in {spots:?}");
        assert!(!positions(camp).is_empty(), "{camp} has free F2P spawns");
    }
}

#[test]
fn the_planner_offers_the_robe_farms() {
    assert_eq!(spot("black_robe").as_deref(), Some("dark_wizards"));
    assert_eq!(spot("blackwizhat").as_deref(), Some("dark_wizards"));
    assert_eq!(spot("wizards_robe").as_deref(), Some("wizards"));
    let legs = crate::obtain_legs::production_legs("black_robe");
    assert!(legs.iter().any(|leg| leg.method == "farm:black_robe"), "farm leg offered: {:?}", legs.iter().map(|leg| &leg.method).collect::<Vec<_>>());
    assert_eq!(crate::combat::fight_spot("farm:black_robe").as_deref(), Some("dark_wizards"));
}

#[test]
fn a_robe_farm_asks_for_a_bot_that_survives_the_spell() {
    let mut fresh = crate::expand::ReadyCtx::blind(0.5);
    fresh.levels = ["attack", "strength", "defence"].iter().map(|skill| (skill.to_string(), 1)).chain([("hitpoints".to_string(), 10)]).collect();
    fresh.combat = 3;
    assert!(!super::drop_farm_fit("farm:black_robe", &fresh), "earth strike kills a 10-hp bot");
    let mut strong = crate::expand::ReadyCtx::blind(0.5);
    strong.levels = ["attack", "strength", "defence", "hitpoints"].iter().map(|skill| (skill.to_string(), 40)).collect();
    strong.combat = 50;
    assert!(super::drop_farm_fit("farm:black_robe", &strong));
    assert!(super::drop_farm_fit("farm:wizards_robe", &strong));
}

use super::{kept_gear, plan_gear, spare_gear_units, unworn_upgrade};
use lifescape_gamedata::gear::{Style, SHIELD, WEAPON};

/// Expected price as the brain gives it for untraded objects: the high
/// alchemy value (the natural floor).
fn alch_price(item: &str) -> i64 {
    lifescape_gamedata::objs_by_name(item).into_iter().next().map(|obj| obj.alch_high).unwrap_or(1).max(1)
}

fn names(wants: &[super::GearWant]) -> Vec<&str> {
    wants.iter().map(|want| want.item.as_str()).collect()
}

const FIGHTER: [(&str, i64); 4] = [("attack", 50), ("defence", 50), ("strength", 50), ("hitpoints", 50)];

/// Live 2026-11-14: level 50 fighters in a bronze med helm and an iron
/// dagger bid on a BRONZE scimitar only. With the coins, a fighter wants
/// the best piece of every slot its levels open, all at once.
#[test]
fn a_rich_fighter_wants_the_best_piece_of_every_slot() {
    let owned = vec!["bronze_med_helm".to_string(), "iron_dagger".to_string()];
    let wants = plan_gear(Style::Melee, &FIGHTER, &[], &owned, 1_000_000, &alch_price);
    let items = names(&wants);
    eprintln!("{wants:?}");
    assert!(wants[0].item.starts_with("rune_"), "attack 50: a rune weapon (scimitar, longsword or battleaxe by score), {items:?}");
    assert!(items.iter().any(|item| item.starts_with("rune_") && (item.ends_with("platelegs") || item.ends_with("plateskirt"))), "{items:?}");
    assert!(items.contains(&"rune_full_helm"), "{items:?}");
    assert!(items.contains(&"rune_kiteshield"), "{items:?}");
    assert!(!items.contains(&"rune_platebody"), "the rune platebody needs Dragon Slayer: {items:?}");
    assert!(items.len() >= 6, "body, legs, helm, shield, weapon and more: {items:?}");
    assert_eq!(wants[0].wearpos, WEAPON, "the weapon leads");
}

/// The budget picks the tier: the dearest slot steps down until the
/// expected prices fit, every ceiling covers its expected price and the
/// ceilings share the budget.
#[test]
fn a_thin_wallet_steps_the_dearest_slots_down() {
    let owned = vec!["bronze_med_helm".to_string(), "iron_dagger".to_string()];
    let budget = 3000;
    let wants = plan_gear(Style::Melee, &FIGHTER, &[], &owned, budget, &alch_price);
    let items = names(&wants);
    eprintln!("{wants:?}");
    assert!(!items.iter().any(|item| item.starts_with("rune_")), "rune is out of reach at 3000: {items:?}");
    let total: i64 = wants.iter().map(|want| want.expected).sum();
    assert!(total <= budget, "expected prices fit the budget: {total}");
    assert!(wants.iter().all(|want| want.ceiling >= want.expected));
    let ceilings: i64 = wants.iter().map(|want| want.ceiling).sum();
    assert!(ceilings <= budget, "the ceilings share the budget: {ceilings}");
    assert!(wants.iter().any(|want| want.wearpos == WEAPON), "a weapon upgrade still fits: {items:?}");
    assert!(plan_gear(Style::Melee, &FIGHTER, &[], &owned, 0, &alch_price).is_empty(), "no coins, no bids");
}

/// Owning the best piece of a slot ends that slot's want; a better piece
/// the bot cannot wear yet is never wanted.
#[test]
fn owned_or_unwearable_pieces_are_not_wanted() {
    let low = [("attack", 1), ("defence", 1), ("strength", 1)];
    let wants = plan_gear(Style::Melee, &low, &[], &["bronze_scimitar".to_string()], 100_000, &alch_price);
    let items = names(&wants);
    assert!(!items.iter().any(|item| item.ends_with("scimitar")), "level 1 owns the only scimitar it may wield: {items:?}");
    assert!(!items.iter().any(|item| item.starts_with("rune_") || item.starts_with("mithril_")), "{items:?}");
}

/// Ranged wants a bow and ranged armour, never a shield.
#[test]
fn a_ranger_wants_a_bow_and_no_shield() {
    let levels = [("ranged", 40), ("defence", 40), ("attack", 1)];
    let wants = plan_gear(Style::Ranged, &levels, &[], &[], 1_000_000, &alch_price);
    let items = names(&wants);
    eprintln!("{wants:?}");
    assert!(wants.iter().any(|want| want.wearpos == WEAPON && want.item.contains("bow")), "{items:?}");
    assert!(!wants.iter().any(|want| want.wearpos == SHIELD), "{items:?}");
}

/// Replaced pieces become surplus; the best wearable piece of each slot
/// and better ones not wearable yet stay.
#[test]
fn replaced_pieces_are_surplus() {
    let levels = [("attack", 20), ("defence", 20), ("strength", 20)];
    let owned: Vec<String> = ["bronze_scimitar", "mithril_scimitar", "rune_scimitar", "bronze_platebody", "iron_platebody"].iter().map(|name| name.to_string()).collect();
    let keep = kept_gear(&levels, &[], &owned);
    assert!(keep.contains(&"mithril_scimitar".to_string()) && keep.contains(&"rune_scimitar".to_string()), "{keep:?}");
    assert!(keep.contains(&"iron_platebody".to_string()), "{keep:?}");
    assert!(!keep.contains(&"bronze_scimitar".to_string()) && !keep.contains(&"bronze_platebody".to_string()), "{keep:?}");
    let worn = vec!["bronze_scimitar".to_string()];
    assert_eq!(unworn_upgrade(Style::Melee, &levels, &[], &owned, &worn).as_deref(), Some("mithril_scimitar"));
}

/// Live 2026-11-14 (leo_king, pia_brown) : une hache de bûcheron portée
/// n'est pas l'arme du bot ; une arme possédée est une montée à porter
/// (2026-11-26 : celle que le modèle de combat classe d'abord, ici la
/// dague de fer : 4 ticks par coup et poignée piquante contre une masse
/// à 5 ticks dont le bouton « contrôlé » pique aussi).
/// ryan_park : en distance, l'arc banqué bat la dague portée.
#[test]
fn a_worn_woodcutting_axe_is_no_weapon() {
    let levels = [("attack", 54), ("defence", 43), ("strength", 54), ("ranged", 1)];
    let owned: Vec<String> = ["steel_axe", "iron_mace", "iron_dagger"].iter().map(|name| name.to_string()).collect();
    let worn = vec!["steel_axe".to_string()];
    assert_eq!(unworn_upgrade(Style::Melee, &levels, &[], &owned, &worn).as_deref(), Some("iron_dagger"));
    let owned: Vec<String> = ["iron_dagger", "shortbow", "bronze_med_helm"].iter().map(|name| name.to_string()).collect();
    let worn = vec!["iron_dagger".to_string(), "bronze_med_helm".to_string()];
    assert_eq!(unworn_upgrade(Style::Ranged, &levels, &[], &owned, &worn).as_deref(), Some("shortbow"));
}

/// Live frank_lane 2026-11-14: a worn bronze med helm kept all 88 banked
/// copies off the market. One spare copy stays, the rest sells; a piece
/// the graph keeps whole stays whole.
#[test]
fn spare_copies_of_kept_gear_sell() {
    let stacks = vec![("bronze_med_helm".to_string(), 88), ("iron_dagger".to_string(), 41), ("black_battleaxe".to_string(), 1), ("staff".to_string(), 7)];
    let gear = vec!["bronze_med_helm".to_string(), "black_battleaxe".to_string(), "staff".to_string()];
    let keep = vec!["staff".to_string()];
    let spares = spare_gear_units(&stacks, &gear, &keep);
    assert_eq!(spares, vec![("bronze_med_helm".to_string(), 87)], "one helm stays, the lone axe stays, the kept staff stays whole");
}

/// User 2026-11-14 ("au moins 1 équipement de combat complet"): a thin
/// budget never drops an EMPTY slot while an upgrade of an owned slot
/// can give way. Equal prices: the old rule dropped the weapon (first
/// slot) and kept the helm upgrade.
#[test]
fn empty_slots_come_before_upgrades() {
    let owned = vec!["bronze_med_helm".to_string()];
    let flat = |_: &str| 10;
    let low = [("attack", 1), ("defence", 1), ("strength", 1)];
    let all = plan_gear(Style::Melee, &low, &[], &owned, 1_000_000, &flat);
    let helm = all.iter().find(|want| want.wearpos == lifescape_gamedata::gear::HEAD).expect("a helm upgrade at level 1");
    let budget = 10 * (all.len() as i64 - 1);
    let wants = plan_gear(Style::Melee, &low, &[], &owned, budget, &flat);
    assert_eq!(wants.len(), all.len() - 1, "{wants:?}");
    assert!(wants.iter().any(|want| want.wearpos == WEAPON), "the empty weapon slot stays: {wants:?}");
    assert!(!wants.iter().any(|want| want.item == helm.item), "the helm upgrade gives way: {wants:?}");
}

/// An Iron plans only what it can obtain without the market (shop-only
/// pieces, `plan_gear_from`'s filter).
#[test]
fn the_filter_bounds_the_candidates() {
    use super::plan_gear_from;
    let shop_only = |item: &str| lifescape_gamedata::obtain::merchant_route(item);
    let wants = plan_gear_from(Style::Melee, &FIGHTER, &[], &[], 1_000_000, &alch_price, &shop_only);
    assert!(!wants.is_empty(), "black pieces, a wooden shield...");
    assert!(wants.iter().all(|want| shop_only(&want.item)), "{wants:?}");
}

/// User 2026-11-16 (Q7): the Champions' Guild sells to every bot that
/// holds its 32 quest points. The black full helm is Valaine's alone: a
/// defence-15 fighter without the points never bids on it (nobody could
/// fill it), with every F2P quest done it is the helm it wants, and the
/// gear pass walks it to the shop (`shop_route_open`).
#[test]
fn champions_guild_pieces_wait_for_the_quest_points() {
    let fighter = [("attack", 15), ("defence", 15), ("strength", 15), ("hitpoints", 15)];
    let wants = plan_gear(Style::Melee, &fighter, &[], &[], 1_000_000, &alch_price);
    assert!(!names(&wants).contains(&"black_full_helm"), "no points, no Valaine: {:?}", names(&wants));
    let every: Vec<String> = lifescape_gamedata::quest_requirements::all_f2p_quests().into_iter().map(|quest| quest.key).collect();
    let done: Vec<&str> = every.iter().map(String::as_str).collect();
    let wants = plan_gear(Style::Melee, &fighter, &done, &[], 1_000_000, &alch_price);
    assert!(names(&wants).contains(&"black_full_helm"), "39 points pass the door: {:?}", names(&wants));
    assert!(super::shop_route_open("black_full_helm", &done));
    assert!(!super::shop_route_open("black_full_helm", &[]));
    assert!(super::shop_route_open("rune_chainbody", &done), "Scavvo sells it upstairs");
    assert!(!super::shop_route_open("rune_chainbody", &["runemysteries"]), "1 point is not 32");
    assert!(super::shop_route_open("bronze_axe", &[]), "the kit axe stays a shop route");
}

/// Live 2026-11-18: felix_rook (defence 76, iron kiteshield, 328k coins)
/// bid on a rune kiteshield nobody sells or smiths (best fleet smith 68)
/// while nathan_t's 529 mithril kiteshields went unsold. The plan reads
/// pieces obtainable NOW: a resting ask, an open shop route, or a way a
/// fleet bot has the level for.
#[test]
fn the_plan_wants_what_can_be_obtained_now() {
    use super::{obtainable_now, plan_gear_from};
    let fighter = [("attack", 76), ("defence", 76), ("strength", 76), ("hitpoints", 76)];
    let owned = vec!["iron_kiteshield".to_string()];
    let fleet_level = |skill: &str| if skill == "smithing" { 68 } else { 40 };
    let asks = ["mithril_kiteshield"];
    let allowed = |item: &str| obtainable_now(item, asks.contains(&item), false, &fleet_level);
    assert!(!allowed("rune_kiteshield"), "no ask, no shop, smithing 99 beyond the fleet");
    assert!(!allowed("adamant_kiteshield"), "smithing 87 beyond the fleet");
    assert!(allowed("mithril_kiteshield"), "a resting ask");
    assert!(allowed("mithril_full_helm"), "a fleet smith at 68 makes it");
    assert!(obtainable_now("rune_kiteshield", false, true, &fleet_level), "an open shop route");
    let wants = plan_gear_from(Style::Melee, &fighter, &[], &owned, 300_000, &alch_price, &allowed);
    let shield = wants.iter().find(|want| want.wearpos == SHIELD).map(|want| want.item.as_str());
    assert_eq!(shield, Some("mithril_kiteshield"), "{:?}", names(&wants));
}

/// The uplift of a want is its score gain over the worn total after it.
#[test]
fn a_want_carries_its_relative_uplift() {
    let owned = vec!["bronze_med_helm".to_string(), "iron_dagger".to_string()];
    let wants = plan_gear(Style::Melee, &FIGHTER, &[], &owned, 1_000_000, &alch_price);
    for want in &wants {
        assert!(want.uplift > 0.0 && want.uplift <= 1.0, "{want:?}");
    }
}

/// User 2026-12-04: the rune platebody (smithing 99) is orderable once a
/// fleet smith stands within the reach window, not before.
#[test]
fn a_piece_is_orderable_within_reach_of_the_fleet_best() {
    use super::orderable;
    let smith = |level: i64| move |skill: &str| if skill == "smithing" { level } else { 1 };
    assert!(orderable("rune_platebody", &smith(89)), "99 is 10 above 89");
    assert!(!orderable("rune_platebody", &smith(88)));
    assert!(orderable("mithril_full_helm", &smith(68)), "obtainable now is orderable too");
    assert!(!orderable("no_such_piece_anywhere", &smith(99)), "no production way");
}

const MAGE: [(&str, i64); 7] = [("attack", 83), ("defence", 83), ("strength", 83), ("hitpoints", 83), ("magic", 75), ("ranged", 1), ("prayer", 71)];

/// Live 2026-12-04 (lily_north): a mage wearing the amulet of magic was
/// planned an amulet of defence every minute (the combat model liked it)
/// while the equip script wears, and `kept_gear` keeps, the flat style
/// best: the plan never wants a piece the flat score ranks below the
/// one held.
#[test]
fn a_mage_in_its_amulet_of_magic_wants_no_other_amulet() {
    let owned = vec!["amulet_of_magic".to_string(), "magic_staff".to_string()];
    let wants = plan_gear(Style::Magic, &MAGE, &[], &owned, 1_000_000, &alch_price);
    assert!(!names(&wants).contains(&"amulet_of_defence"), "{:?}", names(&wants));
}

/// Same loop in melee (frank_shaw): holding the amulet of defence (flat
/// best), the plan asked for an amulet of strength that the equip script
/// would not wear and the sales pass would list.
#[test]
fn a_fighter_wearing_the_flat_best_amulet_wants_no_other() {
    let owned = vec!["amulet_of_defence".to_string(), "iron_dagger".to_string()];
    let wants = plan_gear(Style::Melee, &MAGE, &[], &owned, 1_000_000, &alch_price);
    assert!(!names(&wants).contains(&"amulet_of_strength"), "{:?}", names(&wants));
    // Every piece the plan wants beats the held one on the flat score the
    // equip script and `kept_gear` use (the melee weapon excepted).
    let held = |slot: i64| owned.iter().filter_map(|n| lifescape_gamedata::equipment::by_name(n)).find(|e| e.wearpos == slot);
    for want in wants.iter().filter(|want| want.wearpos != WEAPON) {
        let piece = lifescape_gamedata::equipment::by_name(&want.item).unwrap();
        let current = held(want.wearpos).map_or(0, |h| lifescape_gamedata::gear::score(&h, Style::Melee));
        assert!(lifescape_gamedata::gear::score(&piece, Style::Melee) > current, "{} does not beat the held piece", want.item);
    }
}

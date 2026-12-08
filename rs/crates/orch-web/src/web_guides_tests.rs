//! Guides API on an in-memory store and a fabricated snapshot (never
//! `run/`): the measured fight of a drop farm prices its whole loot, the
//! filters apply, the JSON carries the guide columns.

use super::*;
use std::collections::HashMap;
use lifescape_planner::guide_model::{GuideFilter, Quote, RateAsk, ShopNeed};
use lifescape_store::Store;
use crate::rates_service::Snapshot;
use crate::report_contract::ParsedContract;

fn fight(qty: i64) -> ParsedContract {
    ParsedContract {
        planner_method: "farm:feather".to_string(),
        method_source: "node".to_string(),
        site: "3235,3295,0".to_string(),
        target: "chickens".to_string(),
        tool: "bronze_sword".to_string(),
        combat_style: "melee:attack".to_string(),
        work_ticks: 1200,
        pause_ticks: 0,
        levels: vec![("attack".to_string(), 3)],
        flows: vec![("Feather".to_string(), "loot".to_string(), qty), ("Bones".to_string(), "loot".to_string(), 10), ("Coins".to_string(), "traded".to_string(), 900)],
        units: vec![("kill".to_string(), "chicken".to_string(), 10), ("damage".to_string(), "chicken".to_string(), 30)],
        alerts: Vec::new(),
    }
}

fn parsed() -> crate::rates_service::ParsedReport {
    crate::rates_service::ParsedReport {
        account: "t01".to_string(),
        node_id: "n1".to_string(),
        method: "farm:feather".to_string(),
        script: "melee".to_string(),
        wall_ticks: 1200,
        pause_ticks: 0,
        stop: "budget_exhausted".to_string(),
        level: 3,
        band: 1,
        items: Vec::new(),
        xp: Vec::new(),
    }
}

/// The money guide reads the fight the drop farms measured (its whole
/// loot priced, trades never), with its confidence; filters apply.
#[test]
fn money_guide_prices_the_measured_fight() -> Result<(), lifescape_store::Error> {
    let store = Store::open_in_memory()?;
    let mut snapshot = Snapshot::new();
    for qty in [50, 60, 70] {
        snapshot.record(&parsed(), Some(&fight(qty)), 9);
    }
    let filter = GuideFilter { skill: Some("attack".to_string()), level: Some(3), ..GuideFilter::default() };
    let guide = build_guide(&store, &snapshot, GuideKind::Money, &filter).map_err(lifescape_store::Error::Invalid)?;
    let rows = guide.get("rows").as_arr().cloned().unwrap_or_default();
    let measured = rows
        .iter()
        .find(|row| row.get("method").as_str() == Some("fight:melee/chickens") && row.get("site").as_str() == Some("3235,3295,0"))
        .expect("the measured site has its line");
    assert_eq!(measured.get("family").as_str(), Some("farm"));
    assert_eq!(measured.get("confidence").get("measured").as_bool(), Some(true));
    let flows = measured.get("flows").as_arr().cloned().unwrap_or_default();
    assert!(flows.iter().any(|line| line.get("item").as_str() == Some("feather")), "{flows:?}");
    assert!(flows.iter().all(|line| line.get("cause").as_str() != Some("traded")));
    let attack_at_most = |row: &Value, level: i64| row.get("conditions").as_arr().cloned().unwrap_or_default().iter().all(|condition| condition.get("skill").as_str() != Some("attack") || condition.get("level").as_i64().unwrap_or(0) <= level);
    assert!(rows.iter().all(|row| attack_at_most(row, 3) || row.get("feasibility").get("within_reach").as_bool() == Some(false)));
    for key in ["profit_6000", "xp_6000", "conditions", "feasibility", "priced", "stages", "routes", "other_drops", "band", "tool"] {
        assert!(!matches!(measured.get(key), Value::Null), "{key} column");
    }
    Ok(())
}

/// The query string sets the filter; empty values are no filter.
#[test]
fn query_sets_the_filter() {
    let params = crate::web::parse_query("skill=mining&level=41&family=&quests=doric,runemysteries");
    let filter = filter_of(&params);
    assert_eq!(filter.skill.as_deref(), Some("mining"));
    assert_eq!(filter.level, Some(41));
    assert_eq!(filter.family, None);
    assert_eq!(filter.quests_done, vec!["doric".to_string(), "runemysteries".to_string()]);
    assert!(filter.held.is_empty(), "the general guide holds nothing");
    let held = filter_of(&crate::web::parse_query("level=30&held=iron_ore:50,coal:500"));
    assert_eq!(held.held, vec![("iron_ore".to_string(), 50.0), ("coal".to_string(), 500.0)]);
    // The profile of the feasibility (D22): per-skill levels and coins.
    let profile = filter_of(&crate::web::parse_query("level=30&levels=smithing:45,magic:120&coins=2500"));
    assert_eq!(profile.levels, vec![("smithing".to_string(), 45), ("magic".to_string(), 99)]);
    assert_eq!(profile.coins, Some(2500.0));
    assert_eq!(filter.coins, None, "no wallet: capital unjudged");
}

/// D12: a never-traded object's quote carries no current price, only its
/// resting book (a lone bid for one unit is one unit deep); a traded one
/// carries its current price.
#[test]
fn never_traded_quote_carries_its_book_depth() -> Result<(), lifescape_store::Error> {
    let store = Store::open_in_memory()?;
    store.upsert_item(&lifescape_store::Item { item_id: 1095, name: "Leather chaps".to_string(), shop_price: 20, alch_value: 8 })?;
    store.place_order(&lifescape_store::NewOrder { account: "t01".to_string(), side: lifescape_store::OrderSide::Buy, item_id: 1095, quantity: 1, price: 15411, clock: 1, ..Default::default() })?;
    let quote = quote_of(&store, "leather_chaps");
    assert!(!quote.traded);
    assert_eq!(quote.bids, vec![(15411.0, 1.0)]);
    assert!(quote.asks.is_empty());
    // One fill at 400: traded on one fill (thin), the bid clamps the
    // price (D12) and stays in the quote for its one unit.
    store.record_execution(&lifescape_store::NewExecution { item_id: 1095, quantity: 1, price: 400, clock: 2, server_tick: 2, taker_side: Some(lifescape_store::OrderSide::Buy) })?;
    let quote = quote_of(&store, "leather_chaps");
    assert!(quote.traded);
    assert_eq!((quote.median, quote.fills, quote.fill_units), (400.0, 1, 1.0));
    assert_eq!(quote.price, 15411.0, "D12 clamp by the bid");
    assert_eq!(quote.bids, vec![(15411.0, 1.0)]);
    Ok(())
}

/// The shops' window the engine reads (§2): the base stock and the
/// restock of one window, cheapest first, never an unlimited shop; only
/// for an object a shop alone yields in F2P (user 2026-11-28: the market
/// prices everything else, feathers and rune armour included).
#[test]
fn shop_window_is_finite_and_cheapest_first() {
    let steps = super::shop_window("fishing_rod");
    let units: f64 = steps.iter().map(|(_, units, _)| units).sum();
    assert!(units.is_finite() && units > 0.0, "{steps:?}");
    assert!(steps.windows(2).all(|pair| pair[0].0 <= pair[1].0));
    assert!(steps.iter().all(|(_, _, need)| need.is_open()), "fishing rods: no condition");
    assert!(super::shop_window("no_such_object").is_empty());
    for marketed in ["feather", "rune_platebody", "rune_longsword"] {
        assert!(super::shop_window(marketed).is_empty(), "{marketed}: priced by the market alone");
        assert!(super::npc_volume_value(marketed).is_none(), "{marketed}: no shop sale price");
    }
}

/// Wyson's woad leaves are a window too: 10 coins a leaf (20 for a
/// conversation of 2), no condition (user 2026-12-07, dyeing capes).
#[test]
fn a_dialogue_sale_is_a_shop_window() {
    let steps = super::shop_window("woadleaf");
    assert_eq!(steps.first().map(|(price, _, _)| *price), Some(10.0), "{steps:?}");
    assert!(steps.iter().all(|(_, units, need)| units.is_finite() && *units > 0.0 && need.is_open()), "{steps:?}");
}

/// Object id of a debug name in the game data.
fn obj_id(name: &str) -> i64 {
    lifescape_gamedata::objs_by_name(name).first().map(|obj| obj.obj_id as i64).unwrap_or_else(|| panic!("{name} in the dump"))
}

/// Live 2026-11-16 (money level 30: "enchant strung_sapphire_amulet
/// (market)" at 1.24 M/6000): strung and unstrung sapphire amulets share
/// the display "Sapphire amulet". The guide's quote reads the OBJECT
/// (its id in the store), never the first object of a display: the
/// unstrung amulets' 150 asks at 540 are no strung amulet.
#[test]
fn quote_reads_the_object_never_a_shared_display() -> Result<(), lifescape_store::Error> {
    let store = Store::open_in_memory()?;
    let (unstrung, strung) = (obj_id("unstrung_sapphire_amulet"), obj_id("strung_sapphire_amulet"));
    assert!(unstrung < strung, "the unstrung amulet comes first by id");
    for item_id in [unstrung, strung] {
        store.upsert_item(&lifescape_store::Item { item_id, name: "Sapphire amulet".to_string(), shop_price: 900, alch_value: 540 })?;
    }
    store.place_order(&lifescape_store::NewOrder { account: "t01".to_string(), side: lifescape_store::OrderSide::Sell, item_id: unstrung, quantity: 150, price: 540, clock: 1, ..Default::default() })?;
    store.place_order(&lifescape_store::NewOrder { account: "t02".to_string(), side: lifescape_store::OrderSide::Sell, item_id: strung, quantity: 1, price: 805, clock: 1, ..Default::default() })?;
    assert_eq!(quote_of(&store, "strung_sapphire_amulet").asks, vec![(805.0, 1.0)]);
    assert_eq!(quote_of(&store, "unstrung_sapphire_amulet").asks, vec![(540.0, 150.0)]);
    assert_eq!(quote_of(&store, "no_such_object"), Quote { price: 1.0, ..Quote::default() }, "an object the market does not list");
    Ok(())
}

/// The flows of an activity name ITS objects: "Sapphire amulet" in the
/// yield of `enchant:strung_sapphire_amulet` is the strung amulet the
/// spell takes (the first object of that display is the unstrung one).
#[test]
fn an_activity_flows_name_its_own_objects() {
    let ask = RateAsk { method: "enchant:strung_sapphire_amulet".to_string(), style: String::new(), site: None, tool: String::new(), level: 30 };
    let answer = answer_of(&Snapshot::new(), &ask, 9).expect("the game prior answers");
    let input = answer.flows.iter().find(|(_, cause, qty)| cause == "input" && *qty < 0.0).expect("an input flow");
    assert_eq!(input.0, "strung_sapphire_amulet", "{:?}", answer.flows);
    assert!(answer.flows.iter().any(|(item, cause, _)| item == "amulet_of_magic" && cause == "product"), "{:?}", answer.flows);
    assert!(answer.units.iter().all(|(_, subject, _)| subject != "unstrung_sapphire_amulet"), "{:?}", answer.units);
    assert_eq!(crate::rates_names::debug_of("Sapphire amulet"), "unstrung_sapphire_amulet", "outside an activity: the first object");
    // Stringing takes the unstrung amulet and makes the strung one: the
    // side of the flow tells them apart.
    let ask = RateAsk { method: "string:unstrung_sapphire_amulet".to_string(), ..ask };
    let answer = answer_of(&Snapshot::new(), &ask, 9).expect("the game prior answers");
    assert!(answer.flows.iter().any(|(item, cause, qty)| item == "unstrung_sapphire_amulet" && cause == "input" && *qty < 0.0), "{:?}", answer.flows);
    assert!(answer.flows.iter().any(|(item, cause, qty)| item == "strung_sapphire_amulet" && cause == "product" && *qty > 0.0), "{:?}", answer.flows);
}

/// End to end: the 100 % market enchant buys STRUNG amulets; one ask
/// and no F2P shop stock hold no lot: the line keeps its economy (the
/// one ask's price, never the unstrung amulets'), infeasible (D22).
#[test]
fn market_enchant_buys_strung_amulets() -> Result<(), lifescape_store::Error> {
    let store = Store::open_in_memory()?;
    let (unstrung, strung, magic) = (obj_id("unstrung_sapphire_amulet"), obj_id("strung_sapphire_amulet"), obj_id("amulet_of_magic"));
    for (item_id, name) in [(unstrung, "Sapphire amulet"), (strung, "Sapphire amulet"), (magic, "Amulet of magic")] {
        store.upsert_item(&lifescape_store::Item { item_id, name: name.to_string(), shop_price: 900, alch_value: 540 })?;
    }
    store.place_order(&lifescape_store::NewOrder { account: "t01".to_string(), side: lifescape_store::OrderSide::Sell, item_id: unstrung, quantity: 5000, price: 540, clock: 1, ..Default::default() })?;
    store.place_order(&lifescape_store::NewOrder { account: "t02".to_string(), side: lifescape_store::OrderSide::Sell, item_id: strung, quantity: 1, price: 805, clock: 1, ..Default::default() })?;
    for clock in 0..5 {
        store.record_execution(&lifescape_store::NewExecution { item_id: magic, quantity: 1, price: 12134, clock: 2 + clock, server_tick: 2 + clock, taker_side: Some(lifescape_store::OrderSide::Sell) })?;
    }
    let filter = GuideFilter { level: Some(30), family: Some("market".to_string()), ..GuideFilter::default() };
    let guide = build_guide(&store, &Snapshot::new(), GuideKind::Money, &filter).map_err(lifescape_store::Error::Invalid)?;
    let rows = guide.get("rows").as_arr().cloned().unwrap_or_default();
    let enchant = rows.iter().find(|row| row.get("method").as_str() == Some("enchant:strung_sapphire_amulet")).expect("the market enchant line");
    let flows = enchant.get("flows").as_arr().cloned().unwrap_or_default();
    assert!(flows.iter().any(|line| line.get("item").as_str() == Some("strung_sapphire_amulet") && line.get("cause").as_str() == Some("input")), "{flows:?}");
    assert!(flows.iter().all(|line| line.get("item").as_str() != Some("unstrung_sapphire_amulet")), "{flows:?}");
    let input = flows.iter().find(|line| line.get("item").as_str() == Some("strung_sapphire_amulet")).expect("strung input");
    assert!(input.get("unit_price").as_f64().is_some_and(|price| (price - 805.0).abs() < 1e-6), "the strung ask, never the unstrung 540: {input:?}");
    let condition = enchant.get("conditions").as_arr().cloned().unwrap_or_default().into_iter().find(|condition| condition.get("kind").as_str() == Some("market") && condition.get("item").as_str() == Some("strung_sapphire_amulet")).expect("its market condition");
    assert_eq!(condition.get("asks").as_f64(), Some(1.0), "{condition:?}");
    assert_eq!(enchant.get("feasibility").get("state").as_str(), Some("infeasible"), "one strung amulet for sale: {enchant:?}");
    Ok(())
}

/// `value` without the bucket ages (wall clock: two builds a second
/// apart differ there only).
fn without_ages(value: &Value) -> Value {
    match value {
        Value::Obj(map) => Value::Obj(map.iter().filter(|(key, _)| key.as_str() != "age_secs").map(|(key, inner)| (key.clone(), without_ages(inner))).collect()),
        Value::Arr(items) => Value::Arr(items.iter().map(without_ages).collect()),
        other => other.clone(),
    }
}

/// The precomputed set (`guides_store`) read with a filter serves what a
/// direct build of that filter gives, at a band's last level and in the
/// catalogue; a level under it says what it approximates; the set's
/// age and cost ride the answer.
#[test]
fn the_precomputed_set_serves_what_a_direct_build_gives() -> Result<(), lifescape_store::Error> {
    let store = Store::open_in_memory()?;
    let mut snapshot = Snapshot::new();
    for qty in [50, 60, 70] {
        snapshot.record(&parsed(), Some(&fight(qty)), 9);
    }
    let set = crate::guides_store::build_set(&store, &snapshot, &StoreWaits::default());
    assert_eq!(set.money_bands.len(), 20, "one view per band");
    assert_eq!(crate::guides_store::band_levels().first(), Some(&5));
    assert_eq!(crate::guides_store::band_levels().last(), Some(&99));
    let reads = [
        (GuideKind::Money, GuideFilter { skill: Some("attack".to_string()), level: Some(5), ..GuideFilter::default() }),
        (GuideKind::Money, GuideFilter { family: Some("market".to_string()), ..GuideFilter::default() }),
        (GuideKind::Training, GuideFilter { level: Some(30), skill: Some("smithing".to_string()), ..GuideFilter::default() }),
        (GuideKind::Training, GuideFilter { skill: Some("attack".to_string()), ..GuideFilter::default() }),
    ];
    for (kind, filter) in reads {
        let served = read_guide(&set, kind, &filter);
        let built = build_guide(&store, &snapshot, kind, &filter).map_err(lifescape_store::Error::Invalid)?;
        assert_eq!(without_ages(served.get("rows")), without_ages(built.get("rows")), "{kind:?} {filter:?}");
        assert_eq!(served.get("unrated"), built.get("unrated"), "{kind:?} {filter:?}");
        assert_eq!(served.get("approximate").as_arr().map(Vec::len), Some(0), "exact read");
        assert!(served.get("age_ms").as_i64().is_some() && served.get("cycle_ms").as_i64().is_some());
    }
    let lower = read_guide(&set, GuideKind::Money, &GuideFilter { level: Some(3), ..GuideFilter::default() });
    assert_eq!(lower.get("view_level").as_i64(), Some(5));
    assert_eq!(lower.get("approximate").as_arr().map(Vec::len), Some(1), "{:?}", lower.get("approximate"));
    Ok(())
}

/// D22: without a profile (no level, levels, quests, stock nor coins)
/// the API judges no line for a made-up bot: `feasibility` null on every
/// row, `judged` false; a profile given, every row carries its judgement.
#[test]
fn no_profile_judges_no_line() -> Result<(), lifescape_store::Error> {
    let store = Store::open_in_memory()?;
    let mut snapshot = Snapshot::new();
    for qty in [50, 60, 70] {
        snapshot.record(&parsed(), Some(&fight(qty)), 9);
    }
    let set = crate::guides_store::build_set(&store, &snapshot, &StoreWaits::default());
    for kind in [GuideKind::Money, GuideKind::Training] {
        let catalogue = read_guide(&set, kind, &GuideFilter::default());
        let rows = catalogue.get("rows").as_arr().cloned().unwrap_or_default();
        assert!(!rows.is_empty(), "{kind:?}");
        assert_eq!(catalogue.get("judged").as_bool(), Some(false), "{kind:?}");
        assert!(rows.iter().all(|row| matches!(row.get("feasibility"), Value::Null)), "{kind:?}: no line judged without a profile");
        let profiled = read_guide(&set, kind, &GuideFilter { level: Some(30), ..GuideFilter::default() });
        assert_eq!(profiled.get("judged").as_bool(), Some(true), "{kind:?}");
        let rows = profiled.get("rows").as_arr().cloned().unwrap_or_default();
        assert!(rows.iter().all(|row| row.get("feasibility").get("state").as_str().is_some()), "{kind:?}: every line judged for the profile");
    }
    Ok(())
}

/// Economy page « top activities »: the money guide's catalogue (the
/// precomputed set, the same figures as the guides page), never the old
/// rates profit table: its priced lines with no condition impossible
/// for every bot, best profit/6000 first, ten at most.
#[test]
fn economy_top_activities_read_the_money_guide() -> Result<(), lifescape_store::Error> {
    let store = Store::open_in_memory()?;
    let mut snapshot = Snapshot::new();
    for qty in [50, 60, 70] {
        snapshot.record(&parsed(), Some(&fight(qty)), 9);
    }
    let set = crate::guides_store::build_set(&store, &snapshot, &StoreWaits::default());
    let guide = read_guide(&set, GuideKind::Money, &GuideFilter::default());
    // A general top: priced, nothing impossible, and no stock to hold
    // first (a recipe on stock is judged on a bot's own stock, D22).
    let possible = |row: &Value| row.get("priced").as_bool() == Some(true) && row.get("conditions").as_arr().cloned().unwrap_or_default().iter().all(|condition| condition.get("impossible").as_bool() != Some(true) && condition.get("kind").as_str() != Some("stock"));
    let mut want: Vec<(String, String, f64)> = guide
        .get("rows")
        .as_arr()
        .cloned()
        .unwrap_or_default()
        .iter()
        .filter(|row| possible(row))
        .map(|row| (row.get("family").as_str().unwrap_or("").to_string(), row.get("method").as_str().unwrap_or("").to_string(), row.get("profit_6000").as_f64().unwrap_or(f64::NAN)))
        .collect();
    want.sort_by(|left, right| right.2.total_cmp(&left.2));
    want.truncate(10);
    assert!(!want.is_empty(), "the fixture prices lines");
    let activities = crate::web_lives::guide_activities(&set);
    let got: Vec<(String, String, f64)> = activities.iter().map(|row| (row.get("family").as_str().unwrap_or("").to_string(), row.get("method").as_str().unwrap_or("").to_string(), row.get("profit_6000").as_f64().unwrap_or(f64::NAN))).collect();
    assert_eq!(got, want);
    for row in &activities {
        for key in ["band", "style", "site", "confidence"] {
            assert!(!matches!(row.get(key), Value::Null), "{key}: {row:?}");
        }
        assert!(row.get("confidence").get("measured").as_bool().is_some(), "{row:?}");
    }
    Ok(())
}

/// Review lot 2, point 4: every build of the guides (the brain's set and
/// the CLI's rebuild) reads the quote with the order board's claims.
#[test]
fn a_quote_on_the_board_carries_the_claims() -> Result<(), lifescape_store::Error> {
    let store = Store::open_in_memory()?;
    store.upsert_item(&lifescape_store::Item { item_id: 1095, name: "Leather chaps".to_string(), shop_price: 20, alch_value: 8 })?;
    let claims: HashMap<String, i64> = [("leather_chaps".to_string(), 12)].into_iter().collect();
    assert_eq!(quote_on_board(&store, "leather_chaps", &claims).claimed, 12.0);
    assert_eq!(quote_on_board(&store, "leather_chaps", &HashMap::new()).claimed, 0.0);
    Ok(())
}

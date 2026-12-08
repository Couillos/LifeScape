//! The money guide tells the truth (user 2026-11-29, audit): a priced
//! row's profit is backed by its flows, a farm feeding several inputs of
//! a chain is charged once, the market's volume bounds a row, a price
//! resting on an old fill is flagged, a recipe on stock is told apart.

use super::{level, row, Fixture};
use crate::guide_chain::{ChainUnit, Run};
use crate::guide_model::{Family, MoneyRow, Prereqs, Quote, UNCERTAIN_FILL_SECS};
use crate::guide_money::money_guide;

/// Σ flows + folded drops of a priced row: its profit (revenue = Σ of
/// the positive values, cost = Σ of the negative ones).
fn assert_backed(row: &MoneyRow) {
    if !row.priced {
        return;
    }
    let flows: f64 = row.flows.iter().map(|line| line.value_6000).sum::<f64>() + row.other_drops.value_per_6000;
    assert!((flows - row.profit_6000).abs() <= 1.0, "{} {:?}: flows {flows} vs profit {}", row.method, row.family, row.profit_6000);
    assert!((row.revenue_6000 - row.cost_6000 - row.profit_6000).abs() <= 1.0, "{} {:?}: revenue - cost", row.method, row.family);
}

/// A dear steel bar and coal asks at 100: smelting adds value over mining
/// alone (the chain is a row, 2026-12-01) and the market line stays poor,
/// so D17 keeps the mining price and the chain farms its coal.
fn dear_bar_fixture() -> Fixture {
    let mut fixture = Fixture::new();
    fixture.prices.insert("steel_bar", 200.0);
    fixture.quotes.insert("coal", Quote { price: 15.0, traded: true, median: 15.0, fills: 5, fill_units: 500.0, asks: vec![(100.0, 1e9)], ..Quote::default() });
    fixture
}

#[test]
fn every_priced_row_of_the_fixtures_is_backed_by_its_flows() {
    let fixture = dear_bar_fixture();
    for at in [30, 99] {
        let (rows, _) = fixture.run(|engine| money_guide(engine, &level(at)));
        assert!(rows.iter().any(|row| row.family == Family::Chain), "a chain row is checked");
        for row in &rows {
            assert_backed(row);
        }
    }
    // A limited supply keeps the invariant (flows scaled with the row).
    let mut limited = dear_bar_fixture();
    limited.quotes.insert("iron_ore", Quote { price: 10.0, traded: true, median: 10.0, fills: 5, fill_units: 1e9, asks: vec![(10.0, 5.0)], ..Quote::default() });
    let (rows, _) = limited.run(|engine| money_guide(engine, &level(30)));
    for row in &rows {
        assert_backed(row);
    }
}

#[test]
fn a_chain_lists_every_stage_item_with_its_stage() {
    let fixture = dear_bar_fixture();
    let (rows, _) = fixture.run(|engine| money_guide(engine, &level(30)));
    let chain = row(&rows, "smelt:steel_bar", Family::Chain);
    assert!(chain.flows.iter().any(|line| line.item == "steel_bar" && line.stage.is_empty() && line.value_6000 > 0.0), "{:?}", chain.flows);
    // The ore is cheaper bought (a purchase line, stage `buy`); the coal
    // is mined and consumed by the smelter: it cancels, so it is no
    // line and no cost (its stage holds its time).
    assert!(chain.flows.iter().any(|line| line.item == "iron_ore" && line.stage == "buy" && line.value_6000 < 0.0), "{:?}", chain.flows);
    assert!(chain.flows.iter().all(|line| line.item != "coal"), "{:?}", chain.flows);
    assert_eq!(chain.stages.len(), 2);
}

/// A chain unit by hand: a fight feeding TWO inputs of the top recipe.
fn shared_farm_unit() -> ChainUnit {
    let flow = |item: &str, cause: &str, qty: f64| (item.to_string(), cause.to_string(), qty);
    let farm = Run {
        method: "fight:melee/test".to_string(),
        style: String::new(),
        product: "fire".to_string(),
        flows: vec![flow("fire", "loot", 10.0), flow("nature", "loot", 5.0), flow("bones", "loot", 20.0)],
        window_ticks: 6000.0,
        // The fire needs 600 ticks (1 unit at 10 a window), the nature
        // 600 too (half a unit at 5): one fight of 600 ticks, not 1 200.
        ticks: 600.0,
        fed: vec![("fire".to_string(), 1.0), ("nature".to_string(), 0.5)],
        bought: Vec::new(),
        xp: Vec::new(),
    };
    let top = Run {
        method: "craft:test".to_string(),
        style: String::new(),
        product: "wand".to_string(),
        flows: vec![flow("wand", "product", 60.0), flow("fire", "input", -60.0), flow("nature", "input", -30.0)],
        window_ticks: 6000.0,
        ticks: 100.0,
        fed: Vec::new(),
        bought: Vec::new(),
        xp: Vec::new(),
    };
    ChainUnit {
        method: "craft:test".to_string(),
        product: "wand".to_string(),
        ticks_per_unit: 700.0,
        value_consumed: 0.0,
        xp_per_unit: Vec::new(),
        stages: Vec::new(),
        prereqs: Prereqs::default(),
        measured: true,
        bought: Vec::new(),
        gaps: Vec::new(),
        routes: Vec::new(),
        runs: vec![farm, top],
        own_ticks_per_unit: 100.0,
        upstream: Vec::new(),
    }
}

/// The fight's time is charged once and its loot shared: the bones are
/// one line, the fed runes none, the stage credited what the fight earns.
#[test]
fn a_farm_feeding_two_inputs_is_charged_and_credited_once() {
    let mut fixture = Fixture::new();
    fixture.prices.insert("wand", 700.0);
    fixture.prices.insert("bones", 10.0);
    let flows = fixture.run(|engine| crate::guide_chain_row::chain_flows(engine, &shared_farm_unit(), "wand"));
    // 6000 / (600 + 100) units of wand an hour.
    let units = 6000.0 / 700.0;
    assert!((flows.units_per_6000 - units).abs() < 1e-9);
    assert_eq!(flows.lines.iter().filter(|line| line.item == "bones").count(), 1);
    assert!(flows.lines.iter().all(|line| line.item != "fire" && line.item != "nature"), "{:?}", flows.lines);
    let bones = flows.lines.iter().find(|line| line.item == "bones").expect("bones");
    assert!((bones.per_6000 - 2.0 * units).abs() < 1e-9 && bones.stage == "fight:melee/test", "{bones:?}");
    let total: f64 = flows.lines.iter().map(|line| line.value_6000).sum::<f64>() + flows.other.value_per_6000;
    let staged: f64 = flows.stages.iter().map(|stage| stage.profit_6000).sum();
    assert!((total - staged).abs() < 1e-6, "stages {staged} vs flows {total}");
    assert!((flows.stages[0].profit_6000 - 2.0 * units * 10.0).abs() < 1e-6, "the fight is credited its bones once: {:?}", flows.stages);
    assert!((flows.stages.iter().map(|stage| stage.ticks_per_unit).sum::<f64>() - 700.0).abs() < 1e-9, "its 600 ticks once");
}

#[test]
fn the_market_bounds_the_volume_of_a_row() {
    let mut fixture = Fixture::new();
    let (rows, _) = fixture.run(|engine| money_guide(engine, &level(30)));
    let free = row(&rows, "smelt:steel_bar", Family::Market).clone();
    assert!(free.supply_share == 1.0 && !free.supply_limited());
    fixture.quotes.insert("iron_ore", Quote { price: 10.0, traded: true, median: 10.0, fills: 5, fill_units: 1e9, asks: vec![(10.0, 5.0)], ..Quote::default() });
    let (rows, _) = fixture.run(|engine| money_guide(engine, &level(30)));
    let limited = row(&rows, "smelt:steel_bar", Family::Market);
    assert!(limited.supply_limited() && limited.supply_share < 0.11, "{}", limited.supply_share);
    let ore = limited.flows.iter().find(|line| line.item == "iron_ore").expect("ore line");
    assert!((-ore.per_6000 - 5.0).abs() < 1e-9, "no more ore than the asks hold: {}", ore.per_6000);
    // Everything scaled together (products too: sold at the volume made).
    assert!((limited.profit_6000 / free.profit_6000 - limited.supply_share).abs() < 0.05, "{} vs {}", limited.profit_6000 / free.profit_6000, limited.supply_share);
    // D22: still listed, priced, never hidden.
    assert!(limited.priced);
}

/// A price on a fill older than the bound with no live order on its side
/// is flagged, the price itself kept; a live bid or a fresh fill clears it.
#[test]
fn a_price_on_an_old_fill_without_a_live_order_is_uncertain() {
    let stale = |bids: Vec<(f64, f64)>, age: i64| {
        let mut fixture = Fixture::new();
        fixture.quotes.insert("logs", Quote { price: 4.0, traded: true, median: 4.0, fills: 5, fill_units: 1e9, bids, asks: vec![(4.0, 1e9)], last_fill_age_secs: Some(age), ..Quote::default() });
        let (rows, _) = fixture.run(|engine| money_guide(engine, &level(30)));
        row(&rows, "fire:logs", Family::Recipe).clone()
    };
    let old = stale(Vec::new(), UNCERTAIN_FILL_SECS + 1);
    let logs = old.flows.iter().find(|line| line.item == "logs").expect("logs");
    assert!(logs.uncertain && (logs.unit_price - 4.0).abs() < 1e-9, "price kept, flagged: {logs:?}");
    assert!(old.uncertain, "the logs are the row's whole cost");
    assert!(!stale(vec![(3.0, 10.0)], UNCERTAIN_FILL_SECS + 1).flows[0].uncertain, "a live bid backs the price");
    assert!(!stale(Vec::new(), UNCERTAIN_FILL_SECS - 60).uncertain, "a recent fill");
}

#[test]
fn uncertain_rows_rank_after_the_certain_ones() {
    let mut fixture = Fixture::new();
    // The logs are the only cost of the burning: priced on a two-day-old fill.
    fixture.quotes.insert("logs", Quote { price: 4.0, traded: true, median: 4.0, fills: 5, fill_units: 1e9, asks: vec![(4.0, 1e9)], last_fill_age_secs: Some(2 * 86_400), ..Quote::default() });
    let (rows, _) = fixture.run(|engine| money_guide(engine, &level(30)));
    let rank = |row: &MoneyRow| if !row.priced { 2 } else if row.uncertain { 1 } else { 0 };
    assert!(rows.iter().any(|row| row.uncertain), "one uncertain row at least");
    assert!(rows.windows(2).all(|pair| rank(&pair[0]) <= rank(&pair[1])), "certain, uncertain, unpriced");
}

#[test]
fn a_recipe_on_stock_is_a_stock_lot_and_variants_share_a_key() {
    let fixture = Fixture::new();
    let (rows, _) = fixture.run(|engine| money_guide(engine, &level(30)));
    let recipe = row(&rows, "smelt:steel_bar", Family::Recipe);
    assert!(recipe.stock_lot());
    assert!(!row(&rows, "smelt:steel_bar", Family::Market).stock_lot());
    assert!(!row(&rows, "gather:mining/coal", Family::Farm).stock_lot());
    let key = recipe.variant_key();
    assert!(key.starts_with("smelt:steel_bar|recipe|"), "{key}");
    let other = MoneyRow { site: Some((1, 2, 0)), tool: "other".to_string(), style: "x".to_string(), ..recipe.clone() };
    assert_eq!(other.variant_key(), key, "site, tool and style do not split a variant group");
}

/// User 2026-11-29 (a black robe at 310 112 from six bids of one unit,
/// real fills ~191): bids resting above the fills' price are a finite
/// stock of demand. A sale taken mostly by them is uncertain, and so is
/// a folded drop priced by a lone bid; the row counts the folded drops.
#[test]
fn bids_lifting_the_price_and_folded_drops_on_a_lone_bid_are_uncertain() {
    // A traded coal (fills at 15) with a deep bid at 300 above them.
    let mut lifted = Fixture::new();
    lifted.quotes.insert("coal", Quote { price: 15.0, traded: true, median: 15.0, fills: 5, fill_units: 500.0, bids: vec![(300.0, 1e6)], ..Quote::default() });
    let (rows, _) = lifted.run(|engine| money_guide(engine, &level(30)));
    let mine = row(&rows, "gather:mining/coal", Family::Farm);
    assert!(mine.flows.iter().find(|line| line.item == "coal").expect("coal").uncertain, "{:?}", mine.flows);
    assert!(mine.uncertain);
    // Without the lifting bid the same row is certain.
    let (rows, _) = Fixture::new().run(|engine| money_guide(engine, &level(30)));
    assert!(!row(&rows, "gather:mining/coal", Family::Farm).uncertain);
    // A rare drop (folded) valued by one bid of a never-traded object.
    let mut folded = Fixture::new();
    folded.yields.insert("gather:mining/coal", super::answer(&[("coal", "product", 100.0), ("black_robe", "loot", 0.5)], &[("product", "coal", 100.0)]));
    folded.books.insert("black_robe", (vec![(310_112.0, 6.0)], Vec::new()));
    let (rows, _) = folded.run(|engine| money_guide(engine, &level(30)));
    let mine = row(&rows, "gather:mining/coal", Family::Farm);
    let robe = mine.other_drops.list.iter().find(|drop| drop.item == "black_robe").expect("folded robe");
    assert!(robe.uncertain && robe.value_6000 > 100_000.0, "{robe:?}");
    assert!(mine.uncertain, "the folded drop weighs over 10 % of the revenue");
    assert_backed(mine);
}

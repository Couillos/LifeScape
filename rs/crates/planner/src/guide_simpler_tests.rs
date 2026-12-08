//! A chain row is listed only if it beats every simpler plan made of its
//! own steps (each farmed source sold at its own stage), and its
//! production cost counts its farm time (user 2026-12-01).

use super::{answer, level, row, Fixture};
use crate::guide_chain::{chain_unit, Sourcing, TimePrice};
use crate::guide_model::{Family, MoneyRow};
use crate::guide_money::money_guide;

fn chain_of<'a>(rows: &'a [MoneyRow], method: &str) -> Option<&'a MoneyRow> {
    rows.iter().find(|row| row.method == method && row.family == Family::Chain)
}

/// Steel world where the bar sells for `bar`; ore and coal asks are dear,
/// so the chain farms them.
fn steel_world(bar: f64) -> Fixture {
    let mut fixture = Fixture::new();
    fixture.prices.insert("steel_bar", bar);
    for (item, price) in [("iron_ore", 10.0), ("coal", 15.0)] {
        fixture.quotes.insert(item, crate::guide_model::Quote { price, traded: true, median: price, fills: 5, fill_units: 500.0, bids: Vec::new(), asks: vec![(100.0, 1e9)], claimed: 0.0, last_fill_age_secs: None });
    }
    fixture
}

/// Mining coal alone (1500 / hour) earns more than the steel chain at 50
/// a bar (about 1034): the farmed source sold alone wins, no chain row.
#[test]
fn a_chain_its_farm_sold_alone_beats_is_not_listed() {
    let (rows, _) = steel_world(50.0).run(|engine| money_guide(engine, &level(30)));
    assert!(chain_of(&rows, "smelt:steel_bar").is_none(), "the coal farm sold alone earns more");
    // Its other families stay listed (alternatives, never simpler plans).
    row(&rows, "smelt:steel_bar", Family::Recipe);
    row(&rows, "smelt:steel_bar", Family::Market);
    // A tie goes to the simpler plan too: the chain at the coal's own 1500.
    let tie = 1500.0 * 230.0 / 6000.0;
    let (rows, _) = steel_world(tie).run(|engine| money_guide(engine, &level(30)));
    assert!(chain_of(&rows, "smelt:steel_bar").is_none(), "a tie is no row");
}

/// The bar at 200 makes the smelting add value: the row is listed and
/// keeps the best step (the coal farm) with the gain over it.
#[test]
fn a_chain_whose_transformation_adds_value_keeps_the_best_step() {
    let (rows, _) = steel_world(200.0).run(|engine| money_guide(engine, &level(30)));
    let chain = chain_of(&rows, "smelt:steel_bar").expect("the chain adds value");
    let simpler = chain.simpler.as_ref().expect("its best simpler plan");
    assert_eq!((simpler.method.as_str(), simpler.product.as_str()), ("gather:mining/coal", "coal"));
    assert!((simpler.profit_6000 - 1500.0).abs() < 1e-6, "{}", simpler.profit_6000);
    assert!(chain.profit_6000 > simpler.profit_6000, "{} vs {}", chain.profit_6000, simpler.profit_6000);
    assert!((chain.profit_6000 - 200.0 * 6000.0 / 230.0).abs() < 1e-6, "{}", chain.profit_6000);
    // The other families carry no simpler plan.
    assert!(rows.iter().filter(|row| row.family != Family::Chain).all(|row| row.simpler.is_none() && row.make_cost.is_none()));
}

/// The unit lists every farmed source, nested ones included, once each.
#[test]
fn the_unit_lists_its_farmed_sources_nested_included() {
    let fixture = steel_world(200.0);
    let price = TimePrice::new(1200.0);
    let unit = fixture.run(|engine| chain_unit(engine, "smelt:steel_bar", "", "steel_bar", 30, 0, &[], Sourcing::Cheapest(price))).expect("chain");
    let mut found: Vec<(&str, &str)> = unit.upstream.iter().map(|sub| (sub.method.as_str(), sub.product.as_str())).collect();
    found.sort();
    assert_eq!(found, vec![("gather:mining/coal", "coal"), ("gather:mining/iron_ore", "iron_ore")]);
}

/// Dagger world: daggers made from steel bars, one bar each, ten a window
/// (600 ticks each: the dagger chain lasts 830 ticks per dagger).
fn dagger_world(dagger: f64) -> Fixture {
    let mut fixture = steel_world(200.0);
    fixture.yields.insert("smith:steel_dagger", answer(&[("steel_dagger", "product", 10.0), ("steel_bar", "input", -10.0)], &[("product", "steel_dagger", 10.0)]));
    fixture.prices.insert("steel_dagger", dagger);
    // Bars are dear to buy (asks at 400): the dagger chain farms them and
    // the market line stays poor.
    fixture.prices.remove("steel_bar");
    fixture.quotes.insert("steel_bar", crate::guide_model::Quote { price: 200.0, traded: true, median: 200.0, fills: 5, fill_units: 2e9, asks: vec![(400.0, 1e9)], ..Default::default() });
    fixture
}

/// A chain stopped at an intermediate product is a simpler plan: the
/// dagger chain beats mining alone but not the steel chain it contains
/// (selling the bars), so it is no row (400: about 2 900 an hour against
/// 5 200); dearer daggers (800: 5 800) make it one, and
/// the best simpler plan is then the steel chain stopped at the bar.
#[test]
fn an_intermediate_stage_is_a_simpler_plan() {
    let (rows, _) = dagger_world(400.0).run(|engine| money_guide(engine, &level(30)));
    chain_of(&rows, "smelt:steel_bar").expect("the steel chain still beats mining alone");
    assert!(chain_of(&rows, "smith:steel_dagger").is_none(), "selling the bars earns more than the daggers at 400");
    let (rows, _) = dagger_world(800.0).run(|engine| money_guide(engine, &level(30)));
    let chain = chain_of(&rows, "smith:steel_dagger").unwrap_or_else(|| panic!("dear daggers add value: {:?}", rows.iter().map(|row| (&row.method, row.family, row.priced, row.profit_6000)).collect::<Vec<_>>()));
    let simpler = chain.simpler.as_ref().expect("simpler plan");
    assert_eq!((simpler.method.as_str(), simpler.product.as_str()), ("smelt:steel_bar", "steel_bar"));
    let steel = chain_of(&rows, "smelt:steel_bar").expect("steel row");
    assert!((simpler.profit_6000 - steel.profit_6000).abs() < 1e-6, "the same machinery: {} vs {}", simpler.profit_6000, steel.profit_6000);
    assert!(chain.profit_6000 > simpler.profit_6000);
}

/// A chain the market gives no volume (a rune nobody sells, nothing
/// makes it) earns 0 because it cannot run: it proves no gain over its
/// steps, so it is no row, whatever they earn (its 0 was compared at
/// first: kept over a losing step, dropped under a winning one). Its
/// market line stays and names the missing rune; once someone sells the
/// rune the chain has a figure and is judged like any other.
#[test]
fn a_chain_without_volume_is_no_row_until_the_market_gives_it_one() {
    let mut fixture = dagger_world(800.0);
    fixture.yields.insert("smith:steel_dagger", answer(&[("steel_dagger", "product", 10.0), ("steel_bar", "input", -10.0), ("unsold_rune", "rune", -10.0)], &[("product", "steel_dagger", 10.0)]));
    let rune = |asks: Vec<(f64, f64)>| crate::guide_model::Quote { price: 5.0, traded: true, median: 5.0, fills: 0, fill_units: 0.0, asks, ..Default::default() };
    fixture.quotes.insert("unsold_rune", rune(Vec::new()));
    let (rows, _) = fixture.run(|engine| money_guide(engine, &level(30)));
    assert!(chain_of(&rows, "smith:steel_dagger").is_none(), "nobody sells the rune: no figure, no row");
    let market = row(&rows, "smith:steel_dagger", Family::Market);
    assert!(market.prereqs.market.iter().any(|need| need.item == "unsold_rune"), "the market line names the missing rune");
    assert!(chain_of(&rows, "smelt:steel_bar").is_some_and(|steel| steel.supply_share > 0.0), "its steel step still runs");
    // Sellers appear: the chain has a figure again and beats its steps.
    fixture.quotes.insert("unsold_rune", rune(vec![(5.0, 1e9)]));
    let (rows, _) = fixture.run(|engine| money_guide(engine, &level(30)));
    let chain = chain_of(&rows, "smith:steel_dagger").expect("the rune is sold: the chain is judged and wins");
    assert!(chain.supply_share > 0.0 && chain.simpler.is_some());
}

/// Production cost = what the chain gives up for a unit except the last
/// stage's own work: the upstream ticks at the bot's price here (170
/// ticks of mining and nothing bought), never only the purchases; the
/// published cost reads it.
#[test]
fn a_chain_costs_its_farm_time() {
    let fixture = steel_world(200.0);
    let price = TimePrice::new(1200.0);
    let unit = fixture.run(|engine| chain_unit(engine, "smelt:steel_bar", "", "steel_bar", 30, 0, &[], Sourcing::Cheapest(price))).expect("chain");
    assert!((unit.own_ticks_per_unit - 60.0).abs() < 1e-9);
    let expected = 170.0 * 1200.0 / 6000.0;
    assert!((unit.make_cost(price) - expected).abs() < 1e-9, "{}", unit.make_cost(price));
    assert!(unit.bought.is_empty(), "nothing is bought: the cost is all farm time");
    let (best, (rows, _)) = fixture.run(|engine| (crate::guide_money::best_profit_outside_chains(engine, 30, &[]).expect("a D17 price"), money_guide(engine, &level(30))));
    let chain = chain_of(&rows, "smelt:steel_bar").expect("chain row");
    let cost = chain.make_cost.expect("the chain's cost");
    assert!((cost - 170.0 * best / 6000.0).abs() < 1e-6, "{cost} vs the D17 price {}", best);
    assert!(cost > 0.0);
    assert_eq!(crate::guide_cost::unit_cost(chain, "steel_bar"), Some(cost));
    assert_eq!(crate::guide_cost::make_costs(std::slice::from_ref(chain)).get("steel_bar"), Some(&cost));
}

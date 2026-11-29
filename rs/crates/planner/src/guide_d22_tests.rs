//! D22 (user 2026-11-17) on fabricated worlds: the guides block nothing.
//! Every row keeps its economy at the current price and carries its
//! conditions; each bot judges a row by `guide_feasible::feasible_for`
//! (its stock, its levels, the market of the moment).

use super::{answer, judged, level, reachable, row, why_not, Fixture};
use crate::guide_feasible::{conditions, Condition, Feasibility};
use crate::guide_model::{Family, GuideFilter, Quote};
use crate::guide_money::money_guide;

/// The alchemy world: iron platebodies alched with nature runes (traded,
/// absorbed by bids: no ask rests) and fire runes (offered). The
/// platebody itself was never traded and nobody offers one; a bid takes
/// plates at 300 (an alched object is priced on the market alone, user
/// 2026-11-28: the shop's price never counts).
fn alchemy_world() -> Fixture {
    let mut fixture = Fixture::new();
    fixture.yields.insert(
        "alch:iron_platebody",
        answer(&[("coins", "product", 1000.0 * 600.0), ("iron_platebody", "input", -1000.0), ("naturerune", "rune", -1000.0), ("firerune", "rune", -5000.0)], &[("input", "iron_platebody", 1000.0)]),
    );
    fixture.quotes.insert("naturerune", Quote { price: 200.0, traded: true, median: 200.0, fills: 5, fill_units: 40.0, ..Quote::default() });
    fixture.prices.insert("firerune", 5.0);
    fixture.books.insert("iron_platebody", (vec![(300.0, 1e9)], Vec::new()));
    fixture
}

fn holding(items: &[(&str, f64)]) -> GuideFilter {
    GuideFilter { level: Some(60), held: items.iter().map(|(item, units)| (item.to_string(), *units)).collect(), ..GuideFilter::default() }
}

/// No row is blocked globally: the alchemy rows keep their economy at the
/// current price although no nature rune is offered (before D22: "asks
/// hold 0", no profit, never accessible); the market row of an object
/// nothing prices stays listed, unpriced, its condition saying why.
#[test]
fn no_row_is_blocked_globally() {
    let fixture = alchemy_world();
    let (rows, _) = fixture.run(|engine| money_guide(engine, &level(60)));
    let recipe = row(&rows, "alch:iron_platebody", Family::Recipe);
    // Listed and priced at the current prices, but at the volume the
    // market really supplies (2026-11-29: no plate and no nature rune is
    // offered, so none of the window's 75 000 coins can be earned).
    assert!(recipe.priced && recipe.supply_share == 0.0 && recipe.profit_6000 == 0.0, "{recipe:?}");
    assert!(recipe.flows.iter().all(|line| line.unit_price > 0.0 || line.cause == "product"), "{recipe:?}");
    let nature = recipe.prereqs.market.iter().find(|need| need.item == "naturerune").expect("nature rune condition");
    assert_eq!((nature.asks, nature.recent, nature.shops, nature.per_lot, nature.priced), (0.0, 40.0, 0.0, 28.0, true), "{nature:?}");
    let market = row(&rows, "alch:iron_platebody", Family::Market);
    assert!(!market.priced && market.profit_6000 == 0.0, "nothing prices a plate to buy: {market:?}");
    assert!(conditions(&market.prereqs).iter().any(|condition| matches!(condition, Condition::Market(need) if need.item == "iron_platebody" && !need.priced)));
    // Every family of the activity is listed, priced rows first.
    let first_unpriced = rows.iter().position(|row| !row.priced).expect("an unpriced row");
    assert!(rows[first_unpriced..].iter().all(|row| !row.priced), "unpriced rows rank last");
}

/// Alchemy for a bot holding its runes and objects: feasible; for a bot
/// with objects and no nature rune (none offered): infeasible, the reason
/// named; for a bot with runes and no object: infeasible on its stock.
#[test]
fn alchemy_is_feasible_for_the_bot_holding_runes_and_objects() {
    let fixture = alchemy_world();
    let stocked = holding(&[("iron_platebody", 40.0), ("naturerune", 40.0), ("firerune", 200.0)]);
    let (rows, _) = fixture.run(|engine| money_guide(engine, &stocked));
    let recipe = row(&rows, "alch:iron_platebody", Family::Recipe);
    assert_eq!(judged(recipe, &stocked), Feasibility::Feasible);
    // Evaluated on its stock: 40 plates of the window's 1000.
    assert!((recipe.profit_6000 - 75_000.0 * 40.0 / 1000.0).abs() < 1e-6, "{}", recipe.profit_6000);
    let runeless = holding(&[("iron_platebody", 40.0), ("firerune", 200.0)]);
    let (rows, _) = fixture.run(|engine| money_guide(engine, &runeless));
    let recipe = row(&rows, "alch:iron_platebody", Family::Recipe);
    let why = why_not(recipe, &runeless);
    assert!(why.contains("naturerune") && why.contains("asks 0"), "{why}");
    let plateless = holding(&[("naturerune", 40.0), ("firerune", 200.0)]);
    let (rows, _) = fixture.run(|engine| money_guide(engine, &plateless));
    assert!(why_not(row(&rows, "alch:iron_platebody", Family::Recipe), &plateless).contains("iron_platebody"));
    // Once nature runes are offered, the bot with plates can buy a lot.
    let mut offered = alchemy_world();
    offered.quotes.insert("naturerune", Quote { price: 200.0, traded: true, median: 200.0, fills: 5, fill_units: 40.0, asks: vec![(210.0, 100.0)], ..Quote::default() });
    let (rows, _) = offered.run(|engine| money_guide(engine, &runeless));
    assert!(reachable(row(&rows, "alch:iron_platebody", Family::Recipe), &runeless));
}

/// Live 2026-11-19 (`alch:rune_platebody`, 36.2 M a window, 21 mages in
/// the D3 review replay): the recipe row valued 1 887 plates of HELD
/// stock at the shop's 6 500 and alched them for 26 000 each, though no
/// plate ever traded. Since 2026-11-28 (user: alching removes objects
/// from the market) an alched object is priced on the market alone: no
/// fill and no bid leaves the row unpriced, a bid prices the stock. What
/// can really be bought still bounds the gain a reader takes from it
/// (`supplied_share`: asks + shops over the window's units): 0 here,
/// 3/1 887 with three plates offered.
#[test]
fn a_recipe_gain_is_bounded_by_the_stock_really_offered() {
    let casts = 1887.6;
    let plates = |bids: Vec<(f64, f64)>, asks: Vec<(f64, f64)>| {
        let mut fixture = Fixture::new();
        fixture.yields.insert(
            "alch:rune_platebody",
            answer(&[("coins", "product", 26_000.0 * casts), ("rune_platebody", "input", -casts), ("naturerune", "rune", -casts), ("firerune", "rune", -3.0 * casts)], &[("input", "rune_platebody", casts)]),
        );
        fixture.quotes.insert("naturerune", Quote { price: 311.8, traded: true, median: 311.8, fills: 5, fill_units: 400.0, asks: vec![(320.0, 100_000.0)], ..Quote::default() });
        fixture.quotes.insert("firerune", Quote { price: 1.0, traded: true, median: 1.0, fills: 5, fill_units: 400.0, asks: vec![(1.0, 100_000.0)], ..Quote::default() });
        fixture.npc.insert("rune_platebody", 6500.0);
        fixture.books.insert("rune_platebody", (bids, asks));
        fixture.run(|engine| {
            let (rows, _) = money_guide(engine, &level(60));
            let recipe = row(&rows, "alch:rune_platebody", Family::Recipe).clone();
            let share = crate::guide_money::supplied_share(&recipe);
            (recipe, share)
        })
    };
    let (recipe, share) = plates(Vec::new(), Vec::new());
    assert!(!recipe.priced && recipe.profit_6000 == 0.0, "the shop's 6 500 never prices an alched plate: {}", recipe.profit_6000);
    assert_eq!(share, 0.0, "no plate offered anywhere: no real gain");
    let (_, share) = plates(Vec::new(), vec![(30_000.0, 3.0)]);
    assert!((share - 3.0 / casts).abs() < 1e-9, "three plates offered: {share}");
    let (recipe, _) = plates(vec![(20_000.0, 1e9)], Vec::new());
    let plate = recipe.flows.iter().find(|line| line.item == "rune_platebody").expect("plate line");
    assert!(recipe.priced && (plate.unit_price - 20_000.0).abs() < 1e-9, "the bid prices the stock: {}", plate.unit_price);
}

/// smith:rune_axe as a chain: the runite is mined in the Wilderness,
/// 390 tiles from the bank. No distance limit any more (user 2026-11-24):
/// the site is a combat requirement (its skeletons, the route's hunters)
/// like any other, no longer the impossible `NoSite` condition. A maxed
/// bot can do it, a fresh one is told the combat level.
#[test]
fn rune_axe_chain_reads_the_wilderness_runite_as_combat() {
    let mut fixture = Fixture::new();
    fixture.yields.insert("gather:mining/runite_ore", answer(&[("runite_ore", "product", 4.0)], &[("product", "runite_ore", 4.0)]));
    fixture.yields.insert("smelt:runite_bar", answer(&[("runite_bar", "product", 100.0), ("runite_ore", "input", -100.0), ("coal", "input", -800.0)], &[("product", "runite_bar", 100.0)]));
    fixture.yields.insert("smith:rune_axe", answer(&[("rune_axe", "product", 100.0), ("runite_bar", "input", -100.0)], &[("product", "rune_axe", 100.0)]));
    fixture.prices.insert("rune_axe", 40_000.0);
    let maxed = level(99);
    let (rows, _) = fixture.run(|engine| money_guide(engine, &maxed));
    let chain = row(&rows, "smith:rune_axe", Family::Chain);
    assert!(chain.priced && chain.profit_6000 > 0.0, "its economy stays: {chain:?}");
    let listed = conditions(&chain.prereqs);
    assert!(!listed.contains(&Condition::NoSite), "a far site is no impossible condition: {listed:?}");
    assert!(chain.prereqs.combat > 3 && chain.prereqs.combat < lifescape_gamedata::danger::NEVER, "combat asked: {}", chain.prereqs.combat);
    assert!(listed.iter().any(|condition| matches!(condition, Condition::Combat { .. })), "{listed:?}");
    // The market row: runite bars nothing prices (never traded, no ask,
    // no shop): listed, unpriced, never a made-up profit.
    let market = row(&rows, "smith:rune_axe", Family::Market);
    assert!(!market.priced && market.profit_6000 == 0.0, "{market:?}");
}

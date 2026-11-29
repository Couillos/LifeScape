//! Alchemy in the guides (user 2026-11-28): the object alched is priced
//! on the player market alone, never at a shop's price; an object the
//! market prices nothing leaves the row unpriced. Its runes stay priced
//! as any consumable (a shop when cheaper).

use crate::guide_engine::{market_only_inputs, price_flows, Engine, InputPricing};
use crate::guide_model::{GuideWorld, PriceBasis, Quote, RateAnswer, RateAsk, ShopNeed};

fn alch_answer(item: &str) -> RateAnswer {
    RateAnswer {
        flows: vec![(item.to_string(), "input".to_string(), -1000.0), ("naturerune".to_string(), "rune".to_string(), -1000.0), ("coins".to_string(), "product".to_string(), 39_000_000.0)],
        units: Vec::new(),
        pause_per_6000: 0.0,
        confidence: crate::guide_model::Confidence::default(),
    }
}

/// `traded`: rune_platebody traded at 30 000 with 1e9 units of fills
/// and no ask;
/// otherwise never traded and no bid. A shop pays 6 500 for it and sells
/// it at 6 400; a shop sells nature runes at 100, the market has them at
/// 300.
fn run<T>(traded: bool, body: impl FnOnce(&Engine) -> T) -> T {
    let rate = |_: &RateAsk| Err("unused".to_string());
    let price = move |item: &str| match item {
        // No ask rests: none is served ahead of the stock's sale.
        "rune_platebody" if traded => Quote { price: 30_000.0, traded: true, median: 30_000.0, fills: 5, fill_units: 1e9, ..Quote::default() },
        "naturerune" => Quote { price: 300.0, traded: true, median: 300.0, fills: 5, fill_units: 1e9, asks: vec![(300.0, 1e9)], ..Quote::default() },
        _ => Quote { price: 1.0, traded: false, ..Quote::default() },
    };
    let npc = |item: &str| (item == "rune_platebody").then(|| (6_500.0, ShopNeed::default()));
    let shop = |item: &str| match item {
        "rune_platebody" => vec![(6_400.0, f64::INFINITY, ShopNeed::default())],
        "naturerune" => vec![(100.0, f64::INFINITY, ShopNeed::default())],
        _ => Vec::new(),
    };
    let quest = |_: &str| None;
    let world = GuideWorld { rate: &rate, price: &price, npc_sale: &npc, shop_buy: &shop, market_wait_ticks: None, quest_ticks: &quest, measured: &[] };
    body(&Engine::new(&world))
}

fn input_line(flows: &crate::guide_engine::PricedFlows) -> crate::guide_model::FlowLine {
    flows.lines.iter().find(|line| line.cause == "input").cloned().expect("input line")
}

#[test]
fn only_alchemy_prices_its_input_on_the_market_alone() {
    assert!(market_only_inputs("alch:rune_platebody"));
    assert!(!market_only_inputs("smith:iron_2h_sword"));
    assert!(!market_only_inputs("fight:magic/fire_strike"));
}

#[test]
fn alched_stock_is_worth_its_market_price_never_the_shop() {
    run(true, |engine| {
        let flows = price_flows(engine, &alch_answer("rune_platebody"), Some("coins"), InputPricing::Stock, 1.0, true, &|_, _| false);
        let line = input_line(&flows);
        assert!((line.unit_price - 30_000.0).abs() < 1e-9, "market price, not the shop's 6 500: {}", line.unit_price);
        assert!(flows.priced);
        // Runes are a consumable: the cheaper shop still sells them.
        let rune = flows.lines.iter().find(|line| line.item == "naturerune").expect("rune line");
        assert!((rune.unit_price - 100.0).abs() < 1e-9, "{}", rune.unit_price);
    });
}

#[test]
fn alched_purchase_lifts_the_asks_never_the_shop() {
    run(true, |engine| {
        let flows = price_flows(engine, &alch_answer("rune_platebody"), Some("coins"), InputPricing::Bought, 1.0, true, &|_, _| false);
        let line = input_line(&flows);
        assert!((line.unit_price - 30_000.0).abs() < 1e-9, "the current price past the asks, not the shop's 6 400: {}", line.unit_price);
        let need = flows.market.iter().find(|need| need.item == "rune_platebody").expect("need");
        assert_eq!(need.shops, 0.0, "no shop supply for an alch input");
        // Without the alch rule the shop's 6 400 would win.
        let other = price_flows(engine, &alch_answer("rune_platebody"), Some("coins"), InputPricing::Bought, 1.0, false, &|_, _| false);
        assert!((input_line(&other).unit_price - 6_400.0).abs() < 1e-9);
    });
}

#[test]
fn alched_object_the_market_never_priced_leaves_the_row_unpriced() {
    run(false, |engine| {
        for pricing in [InputPricing::Stock, InputPricing::Bought] {
            let flows = price_flows(engine, &alch_answer("rune_platebody"), Some("coins"), pricing, 1.0, true, &|_, _| false);
            assert!(!flows.priced, "{pricing:?}: nothing on the market prices a rune platebody");
            assert_eq!(input_line(&flows).basis, PriceBasis::Nothing, "{pricing:?}");
        }
    });
}

/// Live 2026-11-29 (user: « pourquoi rune scimitar a un prix de 36.8 »):
/// 1 887 scimitars of owned stock against a current price that one fill
/// backs were valued at that price for one unit and nothing for the
/// rest. Owned stock is worth the current price for every unit.
#[test]
fn owned_stock_is_worth_the_current_price_for_every_unit() {
    let rate = |_: &RateAsk| Err("unused".to_string());
    let price = |item: &str| match item {
        "rune_scimitar" => Quote { price: 69_000.0, traded: true, median: 69_000.0, fills: 5, fill_units: 1.0, asks: vec![(40_085.0, 4.0)], ..Quote::default() },
        "orphan" => Quote { price: 1.0, traded: false, asks: vec![(500.0, 2.0)], ..Quote::default() },
        _ => Quote { price: 1.0, traded: false, ..Quote::default() },
    };
    let npc = |_: &str| None;
    let shop = |_: &str| Vec::new();
    let quest = |_: &str| None;
    let world = GuideWorld { rate: &rate, price: &price, npc_sale: &npc, shop_buy: &shop, market_wait_ticks: None, quest_ticks: &quest, measured: &[] };
    let engine = Engine::new(&world);
    let flows = price_flows(&engine, &alch_answer("rune_scimitar"), Some("coins"), InputPricing::Stock, 1.0, true, &|_, _| false);
    assert!((input_line(&flows).unit_price - 69_000.0).abs() < 1e-9, "{}", input_line(&flows).unit_price);
    // A never-traded object with only an ask: that ask.
    let flows = price_flows(&engine, &alch_answer("orphan"), Some("coins"), InputPricing::Stock, 1.0, false, &|_, _| false);
    assert!((input_line(&flows).unit_price - 500.0).abs() < 1e-9, "{}", input_line(&flows).unit_price);
    assert_eq!(input_line(&flows).basis, PriceBasis::Book);
}

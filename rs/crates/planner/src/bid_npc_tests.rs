//! NPC sellers and services in the cost model (user 2026-12-07, dyeing
//! capes): a dyed cape costs its red cape at the shop plus its dye made at
//! Aggie from woad bought at Wyson; the market ask still wins when cheaper.

use crate::bid_response::{no_alch, no_plan, unit_cost, Producer};
use crate::market_fit::BookView;

fn none(_: &str) -> Option<BookView> {
    None
}

fn crafter(level: &u8) -> u8 {
    *level
}

fn rate(_: &str, _: &str) -> f64 {
    600.0
}

fn with_bot<T>(crafting: u8, held: &dyn Fn(&str) -> i64, run: impl FnOnce(&Producer) -> T) -> T {
    let level_of = move |skill: &str| if skill == "crafting" { crafter(&crafting) } else { 1 };
    let bot = Producer {
        level_of: &level_of,
        held,
        avoid: &[],
        quests_done: &[],
        coin_rate: 0.05,
        units_per_6000: &rate,
        ironman: false,
        seed: 1,
        tick: 0,
        combat: 20,
        position: None,
        free_pass: false,
        planned_level: &no_plan,
        alch_net: &no_alch,
        rate: &crate::work_rate::prior_rate,
        seats: &[],
        cooled: &[],
    };
    run(&bot)
}

fn nothing(_: &str) -> i64 {
    0
}

/// Wyson's woad (10 coins a leaf) and Aggie's fee (5) make a blue dye.
#[test]
fn a_dye_is_made_at_aggie_from_woad_bought_at_wyson() {
    with_bot(1, &nothing, |bot| {
        let dye = unit_cost("bluedye", 1, &none, bot).expect("a blue dye is costed");
        assert!(dye.plan.iter().any(|step| step == "make dye:bluedye"), "{dye:?}");
        assert!(dye.plan.iter().any(|step| step.starts_with("buy woadleaf")), "{dye:?}");
        assert!((dye.coins - 25.0).abs() < 1e-6, "2 woad leaves at 10 + 5 coins of fee: {dye:?}");
    });
}

/// A blue cape: a red cape at the clothes shop (2 coins) plus the dye.
#[test]
fn a_dyed_cape_costs_the_shop_cape_and_the_dye() {
    with_bot(1, &nothing, |bot| {
        let cape = unit_cost("blue_cape", 1, &none, bot).expect("a blue cape is costed");
        assert_eq!(cape.plan.first().map(String::as_str), Some("make mix:blue_cape"), "{cape:?}");
        assert!(cape.plan.iter().any(|step| step.starts_with("shop red_cape")), "{cape:?}");
        assert!(cape.coins > 25.0 && cape.coins < 40.0, "red cape ~2 + dye 25: {cape:?}");
        assert!(cape.ticks > 0.0, "the bot's own time counts: {cape:?}");
    });
}

/// A market ask under the shop's price wins, one above it loses to the
/// shop: no price is ever a floor, the cheaper total decides. The object
/// a bid asks for is never bought at a shop (inputs only).
#[test]
fn a_cheaper_market_ask_beats_the_shop() {
    let asking = |price: i64| move |item: &str| (item == "red_cape").then(|| BookView { bids: Vec::new(), asks: vec![(price, 50)], volume_24h: 10, ..BookView::default() });
    with_bot(1, &nothing, |bot| {
        let cheap = unit_cost("blue_cape", 1, &asking(1), bot).expect("costed");
        assert!(cheap.plan.iter().any(|step| step == "buy red_cape"), "an ask at 1 beats the shop's 2: {cheap:?}");
        let dear = unit_cost("blue_cape", 1, &asking(9), bot).expect("costed");
        assert!(dear.plan.iter().any(|step| step.starts_with("shop red_cape")), "an ask at 9 loses to the shop: {dear:?}");
        assert!(cheap.coins < dear.coins, "{cheap:?} {dear:?}");
        let resale = unit_cost("red_cape", 1, &none, bot);
        assert!(resale.as_ref().is_none_or(|unit| !unit.plan.iter().any(|step| step.starts_with("shop"))), "no shop buy-and-resell: {resale:?}");
    });
}

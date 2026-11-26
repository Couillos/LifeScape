//! The scan memo of the priced training answers like the bare pricing,
//! prices a skill once per scan and forgets it when the scan ends.

use std::cell::Cell;

use super::{row, scoped};
use crate::bid_response::{training_rows, Producer, TrainingRow};
use crate::market_fit::BookView;

fn level_of(_: &str) -> u8 {
    1
}
fn held(_: &str) -> i64 {
    0
}
fn yields(_: &str, _: &str) -> f64 {
    300.0
}
fn market(item: &str) -> Option<BookView> {
    (item == "copper_ore" || item == "tin_ore" || item == "bronze_bar").then(|| BookView { asks: vec![(6, 500)], volume_24h: 30, ..BookView::default() })
}

fn bot() -> Producer<'static> {
    Producer {
        level_of: &level_of,
        held: &held,
        avoid: &[],
        quests_done: &[],
        coin_rate: 0.5,
        units_per_6000: &yields,
        ironman: false,
        seed: 1,
        tick: 0,
        combat: 3,
        position: None,
        free_pass: false,
        planned_level: &crate::bid_response::no_plan,
        alch_net: &crate::bid_response::no_alch,
        rate: &crate::work_rate::prior_rate,
        seats: &[],
        cooled: &[],
    }
}

fn sample(skill: &str) -> TrainingRow {
    TrainingRow { skill: skill.to_string(), method: "m".to_string(), to: 20, coins: 1.0, ticks: 2.0, products_value: 0.0 }
}

/// Same rows with the scope open as without it, for several skills asked
/// again and again.
#[test]
fn a_scan_prices_the_training_as_the_bare_call_does() {
    let bot = bot();
    let asked: Vec<Vec<(String, u8, u8)>> = vec![
        vec![("smithing".to_string(), 1, 20)],
        vec![("mining".to_string(), 1, 15), ("smithing".to_string(), 1, 20)],
        vec![("cooking".to_string(), 1, 30)],
    ];
    let bare: Vec<_> = asked.iter().map(|train| training_rows(train, &market, &bot)).collect();
    assert!(bare.iter().any(Option::is_some), "the fixture prices something: {bare:?}");
    let scanned: Vec<_> = scoped(|| (0..3).flat_map(|_| asked.iter().map(|train| training_rows(train, &market, &bot))).collect());
    for (round, got) in scanned.chunks(asked.len()).enumerate() {
        assert_eq!(got, bare.as_slice(), "round {round} inside the scan");
    }
}

/// One pricing per skill and span inside a scan (a missing answer too),
/// one per call outside; the memo is gone after the scan.
#[test]
fn a_scan_prices_once_and_forgets_after() {
    let calls = Cell::new(0);
    let price = |found: Option<TrainingRow>| {
        calls.set(calls.get() + 1);
        found
    };
    scoped(|| {
        for _ in 0..4 {
            assert_eq!(row("smithing", 1, 20, || price(Some(sample("smithing")))), Some(sample("smithing")));
            assert_eq!(row("magic", 1, 20, || price(None)), None);
        }
        assert_eq!(row("smithing", 1, 25, || price(Some(sample("smithing")))), Some(sample("smithing")), "another span is another key");
    });
    assert_eq!(calls.get(), 3, "smithing 1-20, magic 1-20, smithing 1-25");
    for _ in 0..2 {
        row("smithing", 1, 20, || price(Some(sample("smithing"))));
    }
    assert_eq!(calls.get(), 5, "outside a scan nothing is kept");
}

/// An inner scan joins the outer one and does not close it.
#[test]
fn nested_scans_share_one_memo() {
    let calls = Cell::new(0);
    let price = || {
        calls.set(calls.get() + 1);
        Some(sample("cooking"))
    };
    scoped(|| {
        row("cooking", 1, 10, price);
        scoped(|| row("cooking", 1, 10, price));
        row("cooking", 1, 10, price);
    });
    assert_eq!(calls.get(), 1);
}

fn scimitar_book() -> BookView {
    let prices = [2961, 2896, 2876, 2484, 2434, 2133, 1967, 1930, 1774, 1500, 1400, 1300, 1200, 1100, 1000, 900, 800, 700];
    BookView { bids: prices.iter().map(|price| (*price, 1)).collect(), ..BookView::default() }
}

fn smith_level(skill: &str) -> u8 {
    if skill == "smithing" || skill == "mining" { 20 } else { 1 }
}

fn bars_book(item: &str) -> Option<BookView> {
    match item {
        "bronze_scimitar" => Some(scimitar_book()),
        "bronze_dagger" | "bronze_axe" | "bronze_sword" | "iron_dagger" => Some(scimitar_book()),
        "bronze_bar" => Some(BookView { asks: vec![(5, 146)], volume_24h: 40, ..BookView::default() }),
        _ => None,
    }
}

/// A whole scan (memo open) ranks the lots exactly as the lots weighed one
/// by one without any memo, and the memo is hit on the way.
#[test]
fn a_scan_ranks_the_lots_as_the_bare_calls_do() {
    let (levels, hold): (&dyn Fn(&str) -> u8, &dyn Fn(&str) -> i64) = (&smith_level, &|item: &str| i64::from(item == "hammer"));
    let items = ["bronze_scimitar", "bronze_dagger", "bronze_axe", "bronze_sword", "iron_dagger"];
    let books: Vec<(String, BookView)> = items.iter().map(|item| (item.to_string(), scimitar_book())).collect();
    let mut compared = 0;
    for seed in 0..40u64 {
        let bot = Producer { level_of: levels, held: hold, seed, ..self::bot() };
        let mut bare: Vec<_> = books
            .iter()
            .filter(|(item, _)| crate::bid_response::answers_now(seed, item, 0))
            .filter_map(|(item, view)| crate::bid_response::opportunity(item, view, &bars_book, &bot))
            .filter(|found| crate::bid_response::preempts(found, bot.coin_rate))
            .collect();
        bare.sort_by(|left, right| right.score.total_cmp(&left.score).then_with(|| left.item.cmp(&right.item)));
        let scanned = crate::bid_response::ranked_opportunities(&books, &bars_book, &bot);
        assert_eq!(scanned, bare, "seed {seed}");
        compared += bare.len();
    }
    assert!(compared > 0, "the fixture ranks some lot");
    let (hits, _) = scoped(|| {
        let bot = self::bot();
        let bot = Producer { level_of: levels, held: hold, ..bot };
        for _ in 0..3 {
            crate::bid_response::feasible_lot("bronze_scimitar", 9, &bars_book, &bot);
        }
        super::cost_stats()
    });
    assert!(hits > 0, "the repeats hit the memo");
}

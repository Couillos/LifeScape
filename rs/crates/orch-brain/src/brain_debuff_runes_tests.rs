use super::*;
use lifescape_planner::stock_target::StockStep;

#[test]
fn every_bot_with_magic_3_keeps_one_load_whatever_its_work() {
    let load = load_units(30);
    assert_eq!(load, lifescape_scripts::kit::foe_curse::load_runes(30));
    assert!(!load.is_empty());
    assert!(!load_units(3).is_empty(), "confuse opens at 3");
}

#[test]
fn no_runes_below_magic_3() {
    assert!(load_units(2).is_empty());
    assert!(load_units(1).is_empty());
}

#[test]
fn the_stock_lines_buy_the_load_whatever_the_affinity_and_the_surplus_keeps_one_load() {
    let held = |_: &str| 0;
    let resting = |_: &str| 0;
    let ceiling = |_: &str| Some(5);
    let view = StockView { held: &held, resting: &resting, ceiling_of: &ceiling, market_affinity: 0.0, budget: 100_000 };
    let lines = stock_stock(&view);
    assert!(!lines.is_empty());
    for line in &lines {
        assert!(matches!(line.step, StockStep::Bid { .. }), "{line:?}");
    }
    let skipped = stock_lines(30, &view, &|_| true);
    assert!(skipped.is_empty(), "another motive's bid owns the object");
    // The seller withholds one load: held above it stays offered.
    let load = load_units(30);
    let (rune, units) = load[0].clone();
    let stacks = vec![(rune.clone(), units + 100)];
    let free = lifescape_planner::withhold_reserved(&stacks, &load);
    assert_eq!(free, vec![(rune, 100)]);
}

fn stock_stock(view: &StockView) -> Vec<StockLine> {
    stock_lines(30, view, &|_| false)
}

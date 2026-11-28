//! Floor decay of a resting ask (user 2026-11-28), pure steps.

use crate::market_reprice::QuoteBounds;

fn ask(floor: i64) -> QuoteBounds {
    let row = lifescape_store::Order { side: lifescape_store::OrderSide::Sell, order_id: 1, item_id: 314, account: "a".to_string(), price: 200, remaining: 5, ..lifescape_store::Order::default() };
    QuoteBounds { floor_since_wall: 1000.0, ..QuoteBounds::for_row(&row, floor, 1 << 40) }
}

/// Default sell motive: 36 000 ticks; at 600 ms a tick that is 21 600 s.
const HORIZON: f64 = 21_600.0;

#[test]
fn a_horizon_without_a_sale_lowers_the_floor_ten_percent() {
    let mut bounds = ask(100);
    assert!(!bounds.settle_floor(false, 1000.0 + HORIZON - 1.0, 600.0), "not a whole horizon yet");
    assert!(bounds.settle_floor(false, 1000.0 + HORIZON, 600.0));
    assert_eq!((bounds.floor, bounds.own_floor), (90, 100));
    assert_eq!(bounds.floor_since_wall, 1000.0 + HORIZON);
    assert!(bounds.decayed());
}

#[test]
fn a_late_round_applies_every_missed_horizon() {
    let mut bounds = ask(1000);
    assert!(bounds.settle_floor(false, 1000.0 + 3.0 * HORIZON + 5.0, 600.0));
    assert_eq!(bounds.floor, 729, "three notches");
    assert_eq!(bounds.floor_since_wall, 1000.0 + 3.0 * HORIZON, "the remainder of the clock is kept");
}

#[test]
fn the_floor_stops_at_one_coin() {
    let mut bounds = ask(3);
    bounds.settle_floor(false, 1000.0 + 50.0 * HORIZON, 600.0);
    assert_eq!(bounds.floor, 1);
}

#[test]
fn a_sale_lifts_one_notch_capped_at_the_own_cost_and_restarts_the_clock() {
    let mut bounds = ask(100);
    bounds.settle_floor(false, 1000.0 + 2.0 * HORIZON, 600.0);
    assert_eq!(bounds.floor, 81);
    assert!(bounds.settle_floor(true, 1000.0 + 2.5 * HORIZON, 600.0));
    assert_eq!(bounds.floor, 90);
    assert_eq!(bounds.floor_since_wall, 1000.0 + 2.5 * HORIZON);
    bounds.settle_floor(true, 1000.0 + 2.6 * HORIZON, 600.0);
    bounds.settle_floor(true, 1000.0 + 2.7 * HORIZON, 600.0);
    assert_eq!(bounds.floor, 100, "never over the own cost");
}

#[test]
fn a_bid_never_decays() {
    let mut bounds = ask(100);
    bounds.sell = false;
    assert!(!bounds.settle_floor(false, 1000.0 + 9.0 * HORIZON, 600.0));
    assert_eq!(bounds.floor, 100);
}

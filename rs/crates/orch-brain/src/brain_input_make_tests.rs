use super::*;

#[test]
fn working_the_input_beats_a_dear_purchase() {
    // 300 coins of ore at 0.1 coin/tick = 3000 ticks; mined at 120/6000 = 50.
    assert_eq!(cheaper_input_ticks(3000.0, &[120.0]), 50.0);
}

#[test]
fn a_cheap_purchase_beats_a_slow_way() {
    assert_eq!(cheaper_input_ticks(10.0, &[12.0]), 10.0);
}

#[test]
fn no_usable_way_keeps_the_purchase() {
    assert_eq!(cheaper_input_ticks(777.0, &[]), 777.0);
    assert_eq!(cheaper_input_ticks(777.0, &[0.0, -1.0]), 777.0);
}

#[test]
fn best_of_several_ways() {
    assert_eq!(cheaper_input_ticks(5000.0, &[60.0, 300.0]), 20.0);
}

/// The smelt of 889 bars against the measured ground line (28.6 bars per
/// 6000 ticks): with the ore mined, the smelt wins; priced as a purchase
/// at a poor coin rate it lost (paul_rhodes, 2026-11-25).
#[test]
fn smelt_with_mined_ore_beats_poor_ground_line() {
    use lifescape_planner::cost::{cost_leg, LegCost};
    let ground = LegCost { method: "ground:iron_bar".into(), yield_per_6000: 28.6, input_ticks_per_unit: 0.0 };
    let bought = LegCost { method: "smelt:iron_bar".into(), yield_per_6000: 400.0, input_ticks_per_unit: 1500.0 };
    let mined = LegCost { input_ticks_per_unit: cheaper_input_ticks(1500.0, &[120.0]), ..bought.clone() };
    assert!(cost_leg(889, &bought, 600) > cost_leg(889, &ground, 600), "the bug: purchase grind hides the mining");
    assert!(cost_leg(889, &mined, 600) < cost_leg(889, &ground, 600));
}

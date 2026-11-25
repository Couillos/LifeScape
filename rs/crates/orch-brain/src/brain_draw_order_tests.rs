//! Ambition before market (user 2026-11-24): the order of a goal draw.

use std::cell::Cell;

use crate::brain_draw_order::answered_first;

/// Draw with the three sources given; counts how often the market was
/// weighed (it posts claims: never when the milestone is drawn).
fn draw(market_first: bool, spend: Option<&'static str>, milestone: Option<&'static str>, market: Option<&'static str>) -> (Option<&'static str>, u32) {
    let weighed = Cell::new(0);
    let drawn = answered_first(market_first, &|| spend, &|| milestone, &|| {
        weighed.set(weighed.get() + 1);
        market
    });
    (drawn, weighed.get())
}

#[test]
fn a_drawable_milestone_beats_a_lucrative_bid_and_the_market_is_never_weighed() {
    assert_eq!(draw(false, None, Some("milestone"), Some("bid:steel_2h_sword")), (Some("milestone"), 0));
}

#[test]
fn a_milestone_set_aside_on_a_buy_still_draws_the_whole_market_answer() {
    assert_eq!(draw(true, None, Some("milestone"), Some("bid:gold_bar")), (Some("bid:gold_bar"), 1));
    // No lot: the spend goal, else the planner (None here).
    assert_eq!(draw(true, Some("spend:prayer"), Some("milestone"), None).0, Some("spend:prayer"));
    assert_eq!(draw(true, None, Some("milestone"), None).0, None);
}

#[test]
fn every_milestone_banned_or_none_lets_the_market_answer_else_the_side_goal_path() {
    assert_eq!(draw(false, None, None, Some("bid:mithril_bar")), (Some("bid:mithril_bar"), 1));
    // No answer at all: None, the planner's result (side goal) follows.
    assert_eq!(draw(false, None, None, None), (None, 1));
}

#[test]
fn the_alcher_and_quoting_keep_the_market_first() {
    assert_eq!(draw(true, None, Some("milestone"), Some("alch:rune_axe")), (Some("alch:rune_axe"), 1));
}

#[test]
fn the_spend_goal_keeps_its_slot_ahead_of_the_milestone_once() {
    // Boundary after a milestone goal: the spend goal, then (may_draw false
    // after it) the milestone, never the market in between.
    assert_eq!(draw(false, Some("spend:prayer"), Some("milestone"), Some("bid:x")), (Some("spend:prayer"), 0));
    assert_eq!(draw(false, None, Some("milestone"), Some("bid:x")), (Some("milestone"), 0));
}

//! Plan marché M7 : découverte du prix d'un objet jamais échangé sur
//! des ancrages publics (boutique PNJ, alchimie, coût publié du guide,
//! prix de vente d'une boutique), jamais un prix inventé.

use super::*;
use crate::price::Reference;

const UNTRADED: Reference = Reference { price: 1, traded: false };

fn anchors(shop_sale: Option<i64>, alch_net: Option<i64>, make_cost: Option<i64>, shop_buy: Option<i64>) -> Anchors {
    Anchors { shop_sale, alch_net, make_cost, shop_buy }
}

#[test]
fn anchors_are_known_or_not() {
    assert!(!Anchors::default().known());
    assert!(anchors(None, None, Some(30), None).known());
}

#[test]
fn margins_follow_the_profile() {
    assert!((margin_of(0.0) - 0.05).abs() < 1e-12);
    assert!((margin_of(1.0) - 0.20).abs() < 1e-12);
    assert!((margin_of(7.0) - 0.20).abs() < 1e-12, "clamped");
}

#[test]
fn a_seller_opens_over_the_published_cost_under_the_shop() {
    let cost = anchors(Some(24), None, Some(30), None);
    assert_eq!(ask_open(&cost, 24, 0.10, 999), 33, "30 x 1.10");
    assert_eq!(ask_open(&cost, 40, 0.10, 999), 40, "never under its floor");
    let shop = anchors(Some(24), None, Some(30), Some(31));
    assert_eq!(ask_open(&shop, 24, 0.10, 999), 31, "no buyer pays over the shop");
    assert_eq!(ask_open(&shop, 35, 0.10, 999), 35, "the floor still holds");
    let no_cost = anchors(Some(24), None, None, Some(50));
    assert_eq!(ask_open(&no_cost, 24, 0.10, 48), 48, "no cost: the seller's own rule");
    assert_eq!(ask_open(&no_cost, 24, 0.10, 80), 50, "capped by the shop");
}

#[test]
fn a_buyer_opens_under_its_value() {
    let cost = anchors(Some(24), None, Some(30), None);
    assert_eq!(bid_open(&cost, Some(90), 200, 0.10), Some(30), "never over the published cost");
    assert_eq!(bid_open(&cost, None, 200, 0.10), Some(27), "no own value: the published cost less the margin");
    assert_eq!(bid_open(&cost, Some(25), 200, 0.10), Some(22), "no sellers' floor (user 2026-11-18)");
    assert_eq!(bid_open(&cost, Some(90), 28, 0.10), Some(28), "never over its ceiling");
    assert_eq!(bid_open(&cost, Some(20), 20, 0.10), Some(18), "its value less the margin");
    let shop = anchors(None, None, None, Some(40));
    assert_eq!(bid_open(&shop, Some(90), 200, 0.10), Some(40), "the shop sells at 40");
    assert_eq!(bid_open(&shop, None, 200, 0.10), Some(36), "the shop's price as the value");
    let floor_only = anchors(Some(12), None, None, None);
    assert_eq!(bid_open(&floor_only, Some(90), 200, 0.10), Some(81), "its use value less the margin");
    assert_eq!(bid_open(&floor_only, None, 200, 0.10), Some(1), "no value known: the lowest offer, the sellers decide");
    assert_eq!(bid_open(&Anchors::default(), Some(90), 200, 0.10), None, "no anchor: the buyer's own rule");
}

#[test]
fn untraded_listings_open_on_the_anchors_traded_ones_on_the_price() {
    let cost = anchors(Some(24), None, Some(30), None);
    assert_eq!(listing_open(UNTRADED, None, 20, None, &cost, 0.10), (33, 20), "over the cost, floor at its own keep value");
    assert_eq!(listing_open(UNTRADED, Some(45), 20, None, &cost, 0.10), (45, 20), "a richer bid is taken");
    assert_eq!(listing_open(UNTRADED, None, 20, None, &Anchors::default(), 0.10), (40, 20), "no anchor: twice the keep value");
    assert_eq!(listing_open(UNTRADED, None, 20, None, &anchors(Some(24), None, None, None), 0.10), (40, 20), "the shop's offer is no floor");
    let traded = Reference { price: 60, traded: true };
    assert_eq!(listing_open(traded, None, 20, None, &cost, 0.10), (60, 20), "traded: the current price rules");
    assert_eq!(listing_open(Reference { price: 10, traded: true }, None, 20, None, &cost, 0.10).1, 20, "the floor is the own keep value, never the shop's offer");
}

#[test]
fn untraded_loot_anchors_on_the_cost_else_its_alch_value() {
    let cost = anchors(Some(5), None, Some(30), Some(31));
    assert_eq!(loot_anchor(UNTRADED, Some(12), 5, &cost, 0.10), Some(31), "the cost, capped by the shop");
    let no_cost = anchors(Some(5), None, None, None);
    assert_eq!(loot_anchor(UNTRADED, Some(12), 5, &no_cost, 0.10), Some(12), "its high alchemy value");
    assert_eq!(loot_anchor(UNTRADED, None, 5, &no_cost, 0.10), Some(10), "twice the floor");
    assert_eq!(loot_anchor(Reference { price: 9, traded: true }, Some(12), 5, &cost, 0.10), Some(12), "traded: untouched");
    assert_eq!(loot_anchor(UNTRADED, Some(12), 1, &Anchors::default(), 0.10), Some(12), "no anchor: untouched");
}

/// User 2026-11-18 (point 4, universal): an overstocked seller's floor
/// is the alchemy outlet's buy price, the cast's net less the caster's
/// 10 %: mithril full helm net 753 (858 less a nature at 105) → 677.
#[test]
fn the_alch_outlet_leaves_the_caster_a_tenth() {
    assert_eq!(alch_outlet_price(753), Some(677));
    assert_eq!(alch_outlet_price(1221), Some(1098));
    assert_eq!(alch_outlet_price(1), None, "nothing left for the seller");
    assert_eq!(alch_outlet_price(-40), None, "a losing cast is no outlet");
}

/// Plan prix §2 (user 2026-11-18): 93 % of the listings opened AT their
/// floor, a concession curve with no course. A listing opens at least
/// its floor times the profile margin, one coin above at the least; a
/// standing bid symmetric under its ceiling.
#[test]
fn an_order_opens_with_room_to_concede() {
    assert_eq!(open_over_floor(858, 0.10), 944);
    assert_eq!(open_over_floor(5, 0.05), 6, "at least one coin above");
    assert_eq!(open_over_floor(1, 0.20), 2);
    assert_eq!(bid_under_ceiling(1_000, 0.10), 900);
    assert_eq!(bid_under_ceiling(5, 0.05), 4, "at least one coin under");
    assert_eq!(bid_under_ceiling(1, 0.20), 1, "never under one coin");
}

/// Plan prix §1 (user 2026-11-18, Q1 10 %, Q2 under the making cost): a
/// seller's floor drops 10 % per horizon that ended unsold (net of its
/// sales), down to 1 coin: no alchemy or shop bound (user 2026-11-18:
/// "retire les floor de prix").
#[test]
fn the_floor_learns_from_unsold_horizons() {
    assert_eq!(learned_floor(858, 0), 858);
    assert_eq!(learned_floor(858, 1), 772);
    assert_eq!(learned_floor(858, 3), 625);
    assert_eq!(learned_floor(858, 20), 104, "no outside bound: it keeps falling");
    assert_eq!(learned_floor(858, 64), 1);
    assert_eq!(unsold_horizons(3, 1), 2, "each sale takes one failure back");
    assert_eq!(unsold_horizons(1, 4), 0);
}

#[test]
fn floor_decays_ten_percent_per_horizon_down_to_one_coin() {
    assert_eq!(floor_notch_down(100), 90);
    assert_eq!(floor_notch_down(5), 4, "at least one coin");
    assert_eq!(floor_notch_down(1), 1, "never under 1");
    assert_eq!(decayed_floor(100, 0), 100);
    assert_eq!(decayed_floor(100, 2), 81);
    assert_eq!(decayed_floor(2000, 1), 1800);
    assert_eq!(decayed_floor(10, 1000), 1, "ends on one coin");
}

#[test]
fn a_late_round_applies_every_horizon_it_missed() {
    assert_eq!(horizons_elapsed(35.0, 36.0), 0);
    assert_eq!(horizons_elapsed(36.0, 36.0), 1);
    assert_eq!(horizons_elapsed(110.0, 36.0), 3);
    assert_eq!(horizons_elapsed(-5.0, 36.0), 0);
    assert_eq!(horizons_elapsed(10.0, 0.0), 0);
    assert_eq!(decayed_floor(1000, horizons_elapsed(110.0, 36.0)), 729);
}

#[test]
fn a_sale_lifts_the_floor_one_notch_never_over_the_own_cost() {
    assert_eq!(floor_lifted(90, 100), 100);
    assert_eq!(floor_lifted(81, 100), 90);
    assert_eq!(floor_lifted(100, 100), 100);
    assert_eq!(floor_lifted(150, 100), 100);
    assert_eq!(floor_lifted(1, 100), 2, "at least one coin up");
    assert_eq!(floor_lifted(1, 1), 1);
    assert_eq!(floor_lifted(50, 52), 52);
}

#![forbid(unsafe_code)]
//! Gear ORDERS (user 2026-12-04): the main gear plan only wants pieces
//! obtainable now, so nobody ever bid on a rune platebody (smithing 99)
//! and no smith climbed past 90 (only a buy order lifts a producer, within
//! `DEMAND_REACH_LEVELS`). A slot the main plan does not cover may order a
//! better piece nobody makes yet when a fleet maker can reach its level
//! (`gear_plan::orderable`), with the coins the main plan leaves over. An
//! order is only a standing bid, never a step: once an ask appears the
//! piece is obtainable now and the main plan takes it.
//!
//! An order waits days for its maker, so it lives through what the main
//! plan's bids live through in minutes (live 2026-12-04, 10.7 h after the
//! deploy: 246 order cancels, 23 an hour, 170 of them with the bot's other
//! gear bids at the same second):
//! - a goal of another combat style plans another set: each style holds
//!   its own orders (`order_key`) and the resting orders of the styles not
//!   fought now stay wanted (`kept_orders`, read from the book so a daemon
//!   restart keeps them), like the set the bot keeps on a goal change
//!   (user 2026-11-14);
//! - a wallet dip goes through the held plan's smoothing like any gear
//!   budget (`brain_gear_hold`), never straight to "no order".
//!
//! The orders and the main plan's pieces share ONE gear budget
//! (`one_budget`): the coins a gear bid holds are coins the bot's goal
//! cannot spend.

use lifescape_planner::gear_plan::GearWant;

/// The held-plan key of one account's orders in one combat style.
pub fn order_key(account: &str, style: &str) -> String {
    format!("{account}#orders:{style}")
}

/// Coins left for orders once the main plan's wants are paid.
pub fn order_budget(budget: i64, wants: &[GearWant]) -> i64 {
    (budget - wants.iter().map(|want| want.expected).sum::<i64>()).max(0)
}

/// An order candidate: its slot is free of the main plan, nobody makes it
/// now, a fleet maker can reach it.
pub fn order_allowed(item: &str, wants: &[GearWant], obtainable: &dyn Fn(&str) -> bool, orderable: &dyn Fn(&str) -> bool) -> bool {
    let slot = lifescape_gamedata::equipment::by_name(item).map(|entry| entry.wearpos);
    slot.is_some_and(|slot| !wants.iter().any(|want| want.wearpos == slot)) && !obtainable(item) && orderable(item)
}

/// The order wants: the plan (`plan(order budget, allowed)`) held under
/// `key`, then filtered again (the main plan may have moved since).
pub fn order_wants(
    key: &str,
    wants: &[GearWant],
    budget: i64,
    now_tick: u64,
    signature: &str,
    plan: &dyn Fn(i64, &dyn Fn(&str) -> bool) -> Vec<GearWant>,
    obtainable: &dyn Fn(&str) -> bool,
    orderable: &dyn Fn(&str) -> bool,
) -> Vec<GearWant> {
    let order_budget = order_budget(budget, wants);
    let allowed = |item: &str| order_allowed(item, wants, obtainable, orderable);
    let held = crate::brain_gear_hold::held_wants(key, order_budget, now_tick, signature, &|budget| plan(budget, &allowed));
    held.into_iter().filter(|want| allowed(&want.item)).collect()
}

/// The orders of the combat styles other than the one fought now: the
/// account's resting gear bids (`resting`) on pieces the current style's
/// plan never picks (`planned`; that style plans its own), still nobody's
/// to sell, still in a fleet maker's reach. Read from the book, not from
/// the held plans: a daemon restart empties those, and the orders of
/// every bot on a goal of another style fell 30 min later (live
/// 2026-12-04 12:08-12:15, 18 rune orders of magic-goal bots, tom_king's
/// at 749 093-958 839). Their ceiling is left open (`i64::MAX`): the
/// caller's `one_budget` sets it to their share of the gear budget.
pub fn kept_orders(
    resting: &[String],
    orders: &[GearWant],
    planned: &dyn Fn(&str) -> bool,
    obtainable: &dyn Fn(&str) -> bool,
    orderable: &dyn Fn(&str) -> bool,
    expected: &dyn Fn(&str) -> i64,
) -> Vec<GearWant> {
    let mut kept: Vec<GearWant> = Vec::new();
    for item in resting {
        let known = orders.iter().chain(kept.iter()).any(|other| &other.item == item);
        if known || planned(item) || obtainable(item) || !orderable(item) {
            continue;
        }
        let Some(entry) = lifescape_gamedata::equipment::by_name(item) else { continue };
        kept.push(GearWant { wearpos: entry.wearpos, item: item.clone(), gain: 0, expected: expected(item).max(1), ceiling: i64::MAX, uplift: 0.0 });
    }
    kept
}

/// Every piece the bot bids for shares ONE gear budget, `pot` (live
/// 2026-12-04, 1 h after the orders were held per style): the main plan's
/// ceilings were shares of the whole budget and the orders' shares of the
/// budget less the main pieces' EXPECTED prices, so a bot wanting a
/// 19-coin blue cape bid up to the whole budget on it and again on its
/// rune orders, all its free coins (hill_eric: 2 215 170 on the cape,
/// 2 215 150 on orders; 16 bots' goals blocked for coins in that hour,
/// jane_95 4.7 M in gear bids and 996 coins for its smithing climb).
/// Each ceiling is now its expected price's share of the pot: never
/// raised, never under the expected price.
pub fn one_budget(main: &mut [GearWant], orders: &mut [GearWant], pot: i64) {
    let total: i128 = main.iter().chain(orders.iter()).map(|want| i128::from(want.expected.max(1))).sum();
    if total < 1 {
        return;
    }
    for want in main.iter_mut().chain(orders.iter_mut()) {
        let share = (i128::from(want.expected.max(1)) * i128::from(pot.max(0)) / total) as i64;
        want.ceiling = want.ceiling.min(share.max(want.expected));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lifescape_gamedata::gear::Style;
    use lifescape_planner::gear_plan::plan_gear_from;

    const FIGHTER: [(&str, i64); 4] = [("attack", 80), ("defence", 80), ("strength", 80), ("hitpoints", 80)];

    fn price(_: &str) -> i64 {
        10_000
    }

    fn plan(budget: i64, allowed: &dyn Fn(&str) -> bool) -> Vec<GearWant> {
        plan_gear_from(Style::Melee, &FIGHTER, &["dragon_slayer"], &[], budget, &price, allowed)
    }

    fn all(_: &str) -> bool {
        true
    }
    fn none(_: &str) -> bool {
        false
    }

    #[test]
    fn a_slot_the_main_plan_covers_gets_no_order() {
        let main = plan(1_000_000, &all);
        assert!(!main.is_empty());
        let orders = order_wants("t_covered", &main, 10_000_000, 0, "s", &plan, &none, &all);
        assert!(orders.is_empty(), "every slot is covered: {orders:?}");
    }

    #[test]
    fn an_uncovered_reachable_slot_gets_an_order() {
        let main: Vec<GearWant> = plan(1_000_000, &|item| !item.contains("platebody"));
        let slot = lifescape_gamedata::equipment::by_name("rune_platebody").map(|entry| entry.wearpos).unwrap();
        let main: Vec<GearWant> = main.into_iter().filter(|want| want.wearpos != slot).collect();
        let orders = order_wants("t_uncovered", &main, 100_000_000, 0, "s", &plan, &none, &all);
        assert!(orders.iter().all(|want| want.wearpos == slot), "{orders:?}");
        assert!(!orders.is_empty(), "the body slot is free");
    }

    #[test]
    fn no_budget_left_no_order() {
        let main = plan(1_000_000, &all);
        let spent: i64 = main.iter().map(|want| want.expected).sum();
        assert!(order_wants("t_broke", &main[..1], 0, 0, "s", &plan, &none, &all).is_empty());
        assert_eq!(order_budget(spent, &main), 0);
    }

    #[test]
    fn an_order_lives_through_a_wallet_dip() {
        let main: Vec<GearWant> = plan(1_000_000, &|item| !item.contains("platebody"));
        let slot = lifescape_gamedata::equipment::by_name("rune_platebody").map(|entry| entry.wearpos).unwrap();
        let main: Vec<GearWant> = main.into_iter().filter(|want| want.wearpos != slot).collect();
        let spent: i64 = main.iter().map(|want| want.expected).sum();
        let before = order_wants("t_dip", &main, spent + 1_000_000, 0, "s", &plan, &none, &all);
        assert!(!before.is_empty(), "the body slot is ordered");
        // One pass with every coin spent elsewhere: the smoothed budget holds the order.
        let during = order_wants("t_dip", &main, spent, 60, "s", &plan, &none, &all);
        assert_eq!(during.iter().map(|want| &want.item).collect::<Vec<_>>(), before.iter().map(|want| &want.item).collect::<Vec<_>>());
    }

    #[test]
    fn the_orders_of_another_style_stay_wanted() {
        let main: Vec<GearWant> = plan(1_000_000, &|item| !item.contains("platebody"));
        let slot = lifescape_gamedata::equipment::by_name("rune_platebody").map(|entry| entry.wearpos).unwrap();
        let main: Vec<GearWant> = main.into_iter().filter(|want| want.wearpos != slot).collect();
        let orders = order_wants(&order_key("t_styles", "melee"), &main, 100_000_000, 0, "s", &plan, &none, &all);
        let items = |wants: &[GearWant]| wants.iter().map(|want| want.item.clone()).collect::<Vec<_>>();
        assert!(!orders.is_empty());
        // The bids resting on the book after a restart (no held plan left).
        let resting = items(&orders);
        let magic = |item: &str| lifescape_planner::gear_plan::candidates(Style::Magic).iter().any(|piece| piece.item == item);
        let melee = |item: &str| lifescape_planner::gear_plan::candidates(Style::Melee).iter().any(|piece| piece.item == item);
        let kept = kept_orders(&resting, &[], &magic, &none, &all, &price);
        assert_eq!(items(&kept), resting, "a magic goal keeps the melee orders");
        assert!(kept.iter().all(|want| want.expected == 10_000 && want.ceiling == i64::MAX), "one_budget sets their ceiling: {kept:?}");
        assert!(kept_orders(&resting, &orders, &magic, &none, &all, &price).is_empty(), "a piece the style fought now orders is not kept twice");
        assert!(kept_orders(&resting, &[], &melee, &none, &all, &price).is_empty(), "the style fought now plans its own");
        assert!(kept_orders(&resting, &[], &magic, &all, &all, &price).is_empty(), "a piece someone sells is no order");
        assert!(kept_orders(&resting, &[], &magic, &none, &none, &price).is_empty(), "a piece out of every maker's reach is no order");
    }

    fn want(item: &str, expected: i64, ceiling: i64) -> GearWant {
        GearWant { wearpos: 0, item: item.to_string(), gain: 1, expected, ceiling, uplift: 0.0 }
    }

    /// Live 2026-12-04 (hill_eric): a 19-coin cape held at the whole
    /// budget and rune orders at the whole budget again.
    #[test]
    fn a_cape_and_the_orders_share_one_budget() {
        let pot = 2_215_170;
        let mut main = vec![want("blue_cape", 19, pot)];
        let mut orders = vec![want("rune_platelegs", 38_400, pot / 3), want("rune_kiteshield", 32_640, pot / 3), want("rune_chainbody", 30_000, pot / 3)];
        one_budget(&mut main, &mut orders, pot);
        let committed: i64 = main.iter().chain(orders.iter()).map(|want| want.ceiling).sum();
        assert!(committed <= pot, "{committed} > {pot}");
        assert!(main[0].ceiling < 1_000, "the cape is a 19-coin piece: {}", main[0].ceiling);
        assert!(orders.iter().all(|want| want.ceiling >= want.expected));
    }

    #[test]
    fn one_budget_never_raises_nor_goes_under_the_expected_price() {
        let mut main = vec![want("adamant_platebody", 10_000, 12_000)];
        let mut orders = vec![want("rune_platelegs", 40_000, 41_000)];
        one_budget(&mut main, &mut orders, 10_000_000);
        assert_eq!((main[0].ceiling, orders[0].ceiling), (12_000, 41_000), "a lower held ceiling stays");
        one_budget(&mut main, &mut orders, 1_000);
        assert_eq!((main[0].ceiling, orders[0].ceiling), (10_000, 40_000), "a broke bot still bids its expected price");
        let mut kept = vec![want("rune_platelegs", 40_000, i64::MAX)];
        one_budget(&mut [], &mut kept, 1_000_000);
        assert_eq!(kept[0].ceiling, 1_000_000, "a kept order's open ceiling becomes its share");
    }

    #[test]
    fn a_piece_nobody_can_reach_is_not_ordered() {
        let orders = order_wants("t_unreachable", &[], 100_000_000, 0, "s", &plan, &none, &none);
        assert!(orders.is_empty());
    }
}

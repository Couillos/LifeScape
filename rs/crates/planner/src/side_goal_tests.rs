//! Side goals: no bot idles while its milestones' skills are banned.

use super::{method_banned, side_goal, steer_off_bans, SIDE_PREFIX};
use crate::ambition_catalog::DemandItem;
use crate::expand::ReadyCtx;
use crate::model::{Alternative, GoalKind, Node, NodeKind};

fn banned(skills: &[&str]) -> Vec<String> {
    skills.iter().map(|skill| skill.to_string()).collect()
}

fn bid(item: &str, weight: f64, margin: f64) -> DemandItem {
    DemandItem { asked: false, item: item.to_string(), weight, unmet: 40, margin: Some(margin) }
}

fn nothing_held(_: &str) -> i64 {
    0
}

/// Live 2026-11-13: "every open milestone trains a banned skill
/// (cooking,woodcutting)" idled the bot for 6000 ticks. The heaviest
/// paying demand it can make with a free skill becomes a side goal; a
/// banned skill, an unmet level, a loss or a quota already held never.
#[test]
fn a_banned_bot_serves_the_best_paying_demand_it_can_make() {
    let avoid = banned(&["cooking", "woodcutting"]);
    let fresh = |_: &str| 1u8;
    let demand = vec![
        bid("shrimp", 900.0, 5.0),          // cooking: banned
        bid("logs", 800.0, 3.0),            // woodcutting: banned
        bid("steel_platebody", 700.0, -2.0), // a loss
        bid("bronze_platebody", 600.0, 4.0), // smithing 18: level not met
        bid("bronze_dagger", 100.0, 2.0),    // smithing 1: workable
    ];
    let (goal, origin) = side_goal(&fresh, &avoid, &demand, &nothing_held, false).expect("a side goal");
    assert_eq!(goal, GoalKind::Produce { item: "bronze_dagger".to_string(), count: 40 });
    assert_eq!(origin, format!("{SIDE_PREFIX}demand:bronze_dagger"));
    let stocked = |item: &str| if item == "bronze_dagger" { 40 } else { 0 };
    let (goal, origin) = side_goal(&fresh, &avoid, &demand, &stocked, false).expect("money then");
    assert_eq!((goal, origin.as_str()), (GoalKind::MakeMoney, "side:money"), "quota already held: no production");
}

/// No paying demand: a money goal; Iron never serves the market; with
/// every money skill banned an Iron has nothing (typed by the caller).
#[test]
fn without_demand_the_side_goal_makes_money() {
    let fresh = |_: &str| 1u8;
    let avoid = banned(&["cooking"]);
    assert_eq!(side_goal(&fresh, &avoid, &[], &nothing_held, false).map(|(goal, _)| goal), Some(GoalKind::MakeMoney));
    let paying = vec![bid("copper_ore", 100.0, 2.0)];
    assert_eq!(side_goal(&fresh, &avoid, &paying, &nothing_held, true).map(|(goal, _)| goal), Some(GoalKind::MakeMoney), "Iron: money only");
    let everything = banned(&["fishing", "woodcutting", "mining", "crafting", "strength"]);
    assert_eq!(side_goal(&fresh, &everything, &[], &nothing_held, true), None);
    assert!(side_goal(&fresh, &everything, &[], &nothing_held, false).is_some(), "a non-Iron works through the ban (steer_for_work)");
}

/// Plan P2 (live 2026-11-17, R01): an open leather demand whose only
/// production legs are quarantined is never drawn; the next feasible
/// demand is.
#[test]
fn a_demand_whose_every_leg_is_sick_is_never_drawn() {
    let fresh = |_: &str| 1u8;
    let avoid = banned(&["cooking", "fishing"]);
    let demand = vec![bid("leather", 900.0, 5.0), bid("bronze_dagger", 100.0, 2.0)];
    let legs: Vec<String> = crate::obtain_legs::production_legs("leather").into_iter().map(|leg| leg.method).collect();
    assert!(legs.iter().any(|method| method == "tan:cow_hide"), "leather is tanned: {legs:?}");
    let healthy = super::side_goal_with(&fresh, &avoid, &demand, &nothing_held, false, &|_| false, &|_| true).expect("a side goal");
    assert_eq!(healthy.0, GoalKind::Produce { item: "leather".to_string(), count: 40 }, "leather pays best while its leg works");
    let quarantine = |method: &str| legs.iter().any(|leg| leg == method);
    let (goal, origin) = super::side_goal_with(&fresh, &avoid, &demand, &nothing_held, false, &quarantine, &|_| true).expect("a side goal");
    assert_eq!(goal, GoalKind::Produce { item: "bronze_dagger".to_string(), count: 40 }, "the next feasible demand");
    assert_eq!(origin, format!("{SIDE_PREFIX}demand:bronze_dagger"));
}

/// Melee is one group: a strength ban bans every fight method.
#[test]
fn bans_read_methods_by_skill_group() {
    assert!(method_banned("fight:melee/cows", &banned(&["strength"])));
    assert!(method_banned("gather:fishing/raw_shrimp", &banned(&["fishing"])));
    assert!(!method_banned("gather:fishing/raw_shrimp", &banned(&["woodcutting"])));
    assert!(!method_banned("market:make", &banned(&["fishing", "attack"])), "the maker's post trains nothing");
}

/// A money node resolved onto a banned skill moves to the next ranked
/// method off the bans; all banned is a typed refusal.
#[test]
fn money_resolution_steers_off_banned_skills() {
    let mut node = Node::new("n1", NodeKind::MakeMoney, Vec::new(), 0);
    for method in ["gather:woodcut/logs", "fight:melee/cows"] {
        node.alternatives.push(Alternative { method: method.to_string(), est_ticks: 6000, est_coins: 0 });
    }
    node.method = Some("gather:woodcut/logs".to_string());
    let ctx = ReadyCtx::blind(0.5);
    assert_eq!(steer_off_bans(&mut node, &ctx, &banned(&["fishing"])), Ok(false), "not banned: untouched");
    assert_eq!(steer_off_bans(&mut node, &ctx, &banned(&["woodcutting"])), Ok(true));
    assert_eq!(node.method.as_deref(), Some("fight:melee/cows"));
    node.alternatives.retain(|alt| alt.method != "fight:melee/cows");
    node.method = Some("gather:woodcut/logs".to_string());
    assert!(steer_off_bans(&mut node, &ctx, &banned(&["woodcutting"])).is_err());
}

/// A ban never idles a bot (live 2026-11-14, george_97: "no filler:
/// every workable money method trains a banned skill (strength)" for the
/// whole ban): a money window that must run works through the ban of its
/// best ranked method, never through a filler that just failed.
#[test]
fn a_money_window_works_through_a_ban_rather_than_idling() {
    use super::{steer_for_work, WorkSteer};
    let mut node = Node::new("fill-n459", NodeKind::HaveCoins { amount: 15 }, Vec::new(), 0);
    for method in ["fight:melee/men", "fight:melee/goblins", "gather:woodcut/logs"] {
        node.alternatives.push(Alternative { method: method.to_string(), est_ticks: 6000, est_coins: 0 });
    }
    node.method = Some("fight:melee/men".to_string());
    let mut ctx = ReadyCtx::blind(0.5);
    ctx.tools = vec!["bronze_axe".to_string()];
    let none: Vec<String> = Vec::new();
    assert_eq!(steer_for_work(&mut node, &ctx, &banned(&["strength"]), &none), Ok(WorkSteer::OffBans(true)), "an unbanned method first");
    assert_eq!(node.method.as_deref(), Some("gather:woodcut/logs"));
    node.method = Some("fight:melee/men".to_string());
    let steer = steer_for_work(&mut node, &ctx, &banned(&["strength", "woodcutting"]), &none);
    assert_eq!(steer, Ok(WorkSteer::ThroughBan("attack".to_string())), "all banned: the best ranked works through its ban");
    assert_eq!(node.method.as_deref(), Some("fight:melee/men"));
    // A filler that just failed on melee never runs again at once.
    node.method = Some("fight:melee/men".to_string());
    let steer = steer_for_work(&mut node, &ctx, &banned(&["woodcutting"]), &banned(&["attack"]));
    assert_eq!(steer, Ok(WorkSteer::ThroughBan("woodcutting".to_string())));
    assert_eq!(node.method.as_deref(), Some("gather:woodcut/logs"));
    node.method = Some("fight:melee/men".to_string());
    assert!(steer_for_work(&mut node, &ctx, &none, &banned(&["attack", "woodcutting"])).is_err(), "nothing outside the failed fillers");
}

/// Live 2026-11-25 (1.5 M ticks in 6 h on ground pickups): mining and
/// fishing banned, the first unbanned ranked line was a waterrune pickup
/// at 229 coins per 6000 ticks while the banned ore paid 12965. A way off
/// a ban that pays far less than the way through it loses; one in the
/// band of the best stays off the ban.
#[test]
fn a_poor_ground_line_loses_to_working_through_a_ban() {
    use super::{steer_for_work, WorkSteer};
    let est = |profit: f64| (6000.0 * 1000.0 / (profit + 1000.0)) as u64;
    let ranked = |ground: f64| {
        let mut node = Node::new("fill-n7", NodeKind::HaveCoins { amount: 15 }, Vec::new(), 0);
        for (method, profit) in [("gather:woodcut/logs", 12965.0), ("ground:waterrune", ground)] {
            node.alternatives.push(Alternative { method: method.to_string(), est_ticks: est(profit), est_coins: 0 });
        }
        node.method = Some("gather:woodcut/logs".to_string());
        node
    };
    let mut ctx = ReadyCtx::blind(0.5);
    ctx.tools = vec!["bronze_axe".to_string()];
    let none: Vec<String> = Vec::new();
    let mut node = ranked(229.0);
    let steer = steer_for_work(&mut node, &ctx, &banned(&["woodcutting"]), &none);
    assert_eq!(steer, Ok(WorkSteer::ThroughBan("woodcutting".to_string())), "229 against 12965: the ban is worked through");
    assert_eq!(node.method.as_deref(), Some("gather:woodcut/logs"));
    // A ground line that earns about as much stays the way off the ban.
    let mut node = ranked(12000.0);
    assert_eq!(steer_for_work(&mut node, &ctx, &banned(&["woodcutting"]), &none), Ok(WorkSteer::OffBans(true)));
    assert_eq!(node.method.as_deref(), Some("ground:waterrune"));
    // A failed filler never runs again, however it pays.
    let mut node = ranked(229.0);
    let steer = steer_for_work(&mut node, &ctx, &banned(&["woodcutting"]), &banned(&["woodcutting"]));
    assert_eq!(steer, Ok(WorkSteer::OffBans(true)));
    assert_eq!(node.method.as_deref(), Some("ground:waterrune"));
}

/// Live 2026-11-21: uncut gems (no inputs, so a margin equal to the bid)
/// were farmed by ~20 bots at a few hundredths of a coin per tick. A
/// demand that does not pay for the bot's time is not drawn; the next
/// one that does is; a better price brings the first one back.
#[test]
fn a_demand_that_does_not_pay_for_the_time_is_not_drawn() {
    let fresh = |_: &str| 1u8;
    let avoid = banned(&["cooking", "fishing"]);
    let demand = vec![bid("leather", 900.0, 179.0), bid("bronze_dagger", 100.0, 2.0)];
    let time_value = 0.5;
    // Units per tick of the best way: leather 0.0001 (0.018 coins/tick), dagger 0.5 (1 coin/tick).
    let yield_of = |item: &str| if item == "leather" { 0.0001 } else { 0.5 };
    let pays = |wanted: &DemandItem| super::pays_its_way(wanted.margin.unwrap_or(0.0), yield_of(&wanted.item), time_value);
    let (goal, _) = super::side_goal_with(&fresh, &avoid, &demand, &nothing_held, false, &|_| false, &pays).expect("a side goal");
    assert_eq!(goal, GoalKind::Produce { item: "bronze_dagger".to_string(), count: 40 }, "the crashed gem price pays less than the time");
    let dearer = vec![bid("leather", 900.0, 6469.0), bid("bronze_dagger", 100.0, 2.0)];
    let (goal, _) = super::side_goal_with(&fresh, &avoid, &dearer, &nothing_held, false, &|_| false, &pays).expect("a side goal");
    assert_eq!(goal, GoalKind::Produce { item: "leather".to_string(), count: 40 }, "a price that pays brings it back");
    let nothing = |_: &DemandItem| false;
    let (goal, origin) = super::side_goal_with(&fresh, &avoid, &demand, &nothing_held, false, &|_| false, &nothing).expect("money");
    assert_eq!((goal, origin.as_str()), (GoalKind::MakeMoney, "side:money"));
}

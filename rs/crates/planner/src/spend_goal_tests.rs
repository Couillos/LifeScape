//! Wealth into skill (user 2026-11-24): treasury surplus, the spend
//! plan, the ambition's priority.

use super::{ambition_need, is_spend_origin, may_draw, plan_spend, tranche_funded, working_reserve, SpendLine, Treasury, SPEND_MAX_LEVELS, SPEND_PREFIX};
use crate::ambition::{Ambition, Milestone, MilestoneStatus, Target};
use crate::model::{Archetype, GoalKind, Life, Profile};

fn stone(target: Target, progress: (i64, i64)) -> Milestone {
    Milestone { id: "m".to_string(), label: String::new(), target, status: MilestoneStatus::Pending, progress, blocked_count: 0, origin: "ladder".to_string() }
}

fn life_of(kind: &str, ironman: bool, stones: Vec<Milestone>) -> Life {
    let ambition = Ambition {
        kind: kind.to_string(),
        label: kind.to_string(),
        groups: Vec::new(),
        why: "random".to_string(),
        milestones: stones,
        drawn_at_tick: 0,
        drawn_at: 0,
        rung: 0,
        revisions: Vec::new(),
        pin: None,
        draw_rule: "need".to_string(),
    };
    Life {
        schema: 1,
        account: "t".to_string(),
        created_at: 0,
        seed: 1,
        profile: Profile::new(ironman, 0.5, 0.5, 1, Archetype::Producer),
        goal: GoalKind::MakeMoney,
        nodes: Vec::new(),
        engagement: None,
        active: None,
        history: Vec::new(),
        ambition: Some(ambition),
        goal_origin: None,
        memory: Default::default(),
    }
}

/// A smith climbing 60 -> 70 whose steel line costs 3 coins per XP.
fn smith_cost(skill: &str, from: u8, to: u8) -> f64 {
    if skill != "smithing" {
        return 0.0;
    }
    let xp = (lifescape_gamedata::xp::xp_for_level(u32::from(to)).unwrap() - lifescape_gamedata::xp::xp_for_level(u32::from(from)).unwrap()) as f64 / 10.0;
    xp * 3.0
}

fn treasury(life: &Life, coins: i64, coin_rate: f64) -> Treasury {
    Treasury { coins, ambition_need: ambition_need(life, &smith_cost, &|_, _| 0.0), reserve: working_reserve(coin_rate) }
}

#[test]
fn a_rich_gatherer_has_a_surplus_a_broke_smith_none() {
    let miner = life_of("miner", false, vec![stone(Target::Level { skill: "mining".to_string(), level: 80 }, (70, 80))]);
    let rich = treasury(&miner, 7_000_000, 0.7);
    assert_eq!(rich.ambition_need, 0, "mining buys nothing");
    assert_eq!(rich.surplus(), 7_000_000 - working_reserve(0.7));
    let smith = life_of("smith", false, vec![stone(Target::Level { skill: "smithing".to_string(), level: 70 }, (60, 70))]);
    let broke = treasury(&smith, 40_000, 0.7);
    assert!(broke.ambition_need > 40_000, "the smith's own climb eats its coins first");
    assert_eq!(broke.surplus(), 0);
    let flush = treasury(&smith, 7_000_000, 0.7);
    assert_eq!(flush.surplus(), 7_000_000 - flush.ambition_need - flush.reserve, "the ambition is deducted before the spend goal");
}

#[test]
fn a_coin_milestone_keeps_its_amount_and_done_stones_cost_nothing() {
    let mut done = stone(Target::Level { skill: "smithing".to_string(), level: 70 }, (60, 70));
    done.status = MilestoneStatus::Done;
    let life = life_of("market_maker", false, vec![done, stone(Target::Coins { amount: 2_000_000 }, (500, 2_000_000))]);
    assert_eq!(ambition_need(&life, &smith_cost, &|_, _| 0.0), 2_000_000);
}

#[test]
fn an_ironman_never_draws_and_a_spend_goal_is_followed_by_the_ambition() {
    let mut life = life_of("miner", true, Vec::new());
    assert!(!may_draw(&life), "ironman never uses the market");
    life.profile.ironman = false;
    assert!(may_draw(&life));
    life.goal_origin = Some(format!("{SPEND_PREFIX}firemaking"));
    assert!(is_spend_origin(life.goal_origin.as_deref()));
    assert!(!may_draw(&life), "one spend goal at a time: the next goal is the ambition's");
    life.goal_origin = Some("m3".to_string());
    assert!(may_draw(&life), "a milestone goal ended: the spend goal may come");
}

fn line(method: &str, cost_per_xp: f64, score: f64) -> Option<SpendLine> {
    Some(SpendLine { method: method.to_string(), cost_per_xp, score, ticks_per_xp: score })
}

#[test]
fn the_plan_picks_the_fastest_market_line_and_stops_where_the_surplus_ends() {
    let levels = |skill: &str| if skill == "firemaking" { 1 } else { 30 };
    let lines = |skill: &str, _: u8| match skill {
        "firemaking" => line("fire:willow_logs", 0.5, 2.0),
        "cooking" => line("cook:lobster", 1.0, 3.0),
        _ => None,
    };
    let plan = plan_spend(10_000_000, &["firemaking", "cooking", "prayer"], &levels, &lines).expect("a plan");
    assert_eq!(plan.skill, "firemaking", "best score wins");
    assert_eq!(plan.from, 1);
    assert_eq!(plan.target, 1 + SPEND_MAX_LEVELS, "bounded by the levels of one goal");
    // A small surplus carries fewer levels, and the cost fits it.
    let small = plan_spend(200, &["firemaking"], &levels, &lines).expect("a plan");
    assert!(small.target > 1 && small.target < 1 + SPEND_MAX_LEVELS);
    assert!(small.cost <= 200, "the climb fits the budget: {}", small.cost);
    assert!(plan_spend(0, &["firemaking"], &levels, &lines).is_none(), "no surplus, no goal");
}

#[test]
fn the_plan_stops_at_level_99() {
    let plan = plan_spend(i64::MAX / 4, &["cooking"], &|_| 97, &|_, _| line("cook:shark", 0.1, 1.0)).expect("a plan");
    assert_eq!(plan.target, 99);
}

#[test]
fn a_funded_tranche_is_bought_a_poor_bot_farms() {
    // 5 coins per XP over the band of level 60 (several thousand XP).
    assert!(tranche_funded(5.0, 60, Some(5_000_000.0)));
    assert!(!tranche_funded(5.0, 60, Some(1_000.0)));
    assert!(!tranche_funded(5.0, 60, None), "not judged: never funded");
    assert!(!tranche_funded(-1.0, 60, Some(5_000_000.0)), "a line that earns is no purchase");
}

#[test]
fn a_production_milestone_costs_its_remaining_units() {
    let smith = life_of("smith", false, vec![stone(Target::Produce { item: "adamantite_bar".to_string(), count: 100, skill: "smithing".to_string() }, (40, 100))]);
    let need = ambition_need(&smith, &smith_cost, &|item, units| if item == "adamantite_bar" { units as f64 * 1_500.0 } else { 0.0 });
    assert_eq!(need, 60 * 1_500, "the 60 bars still to make");
    assert_eq!(Treasury { coins: 80_000, ambition_need: need, reserve: working_reserve(0.7) }.surplus(), 0, "the bars come before any spend goal");
}

fn entry(outcome: &str) -> crate::model::HistoryEntry {
    crate::model::HistoryEntry { node: "goal".to_string(), started: 0, ended: 0, outcome: outcome.to_string() }
}

/// Live 2026-11-24 (luke_hill): `goal done -> next goal crafting 30
/// (spend:crafting)` then a new spend goal at the next draw: the close
/// of the goal takes `goal_origin` (`on_goal_closed`), so the check read
/// nothing. The history keeps the origin of the latest goal drawn.
#[test]
fn a_spend_goal_is_followed_by_the_ambition_even_once_its_origin_is_taken() {
    let mut life = life_of("crafter", false, Vec::new());
    life.history = vec![entry("next:mining 80"), entry("done:mining"), entry("next:crafting 30 (spend:crafting)")];
    life.goal_origin = Some("spend:crafting".to_string());
    assert!(!may_draw(&life), "running");
    life.goal_origin = None;
    life.history.push(entry("done:crafting"));
    assert!(!may_draw(&life), "closed, origin taken: the ambition's goal next");
    // The ambition's goal is drawn (a milestone label carries no origin),
    // then it ends: a spend goal may come again.
    life.history.push(entry("next:crafting 40"));
    life.history.push(entry("done:crafting"));
    assert!(may_draw(&life));
    // A spend goal stuck or given back is followed by the ambition too.
    life.history.push(entry("next:smithing 62 (spend:smithing)"));
    life.history.push(entry("stuck:smithing"));
    assert!(!may_draw(&life));
}

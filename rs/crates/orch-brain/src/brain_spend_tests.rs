//! Wealth into skill, brain side (user 2026-11-24): what rich and broke
//! bots draw from a published guide, never mid-milestone, existing lives
//! included; the ambition buys first.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use lifescape_json::{object, str_value, Value};
use lifescape_planner::ambition::{Ambition, Milestone, MilestoneStatus, Target};
use lifescape_planner::guide_model::{Confidence, Family, MoneyRow, Prereqs, Supply, TrainingRow};
use lifescape_planner::guide_read::{MoneyView, TrainingView};
use lifescape_planner::{Archetype, GoalKind, Life, Profile};

use super::spend_goal_for;
use crate::guides_store::GuideSet;

pub(crate) fn row(skill: &str, method: &str, supply: Supply, xp_6000: f64, spent_6000: f64) -> TrainingRow {
    TrainingRow {
        skill: skill.to_string(),
        band: 1,
        method: method.to_string(),
        style: String::new(),
        site: None,
        tool: String::new(),
        supply,
        prereqs: Prereqs::default(),
        xp_6000,
        coins_6000: -spent_6000,
        coins_per_xp: spent_6000 / xp_6000,
        converted_ticks_6000: 0.0,
        effective_xp_6000: xp_6000,
        ticks_to_band_end: None,
        other_xp_6000: Vec::new(),
        quest_xp: 0.0,
        quest_ticks: None,
        flows: Vec::new(),
        routes: Vec::new(),
        confidence: Confidence { runs: 9, ..Confidence::default() },
        price_confidence: "traded",
        priced: true,
    }
}

pub(crate) fn money_line() -> MoneyRow {
    MoneyRow {
        family: Family::Farm,
        method: "gather:woodcut/logs".to_string(),
        style: String::new(),
        site: None,
        tool: String::new(),
        band: 1,
        prereqs: Prereqs::default(),
        flows: Vec::new(),
        other_drops: Default::default(),
        revenue_6000: 30_000.0,
        cost_6000: 0.0,
        profit_6000: 30_000.0,
        xp_6000: Vec::new(),
        extra_ticks_per_6000: 0.0,
        stages: Vec::new(),
        routes: Vec::new(),
        confidence: Confidence::default(),
        price_confidence: "traded",
        priced: true,
        uncertain: false,
        supply_share: 1.0,
        simpler: None,
        make_cost: None,
    }
}

/// A guide of every band holding `rows`.
pub(crate) fn guide(rows: Vec<TrainingRow>) -> Arc<GuideSet> {
    let mut ends: Vec<u8> = (1..=19).map(|step| step * 5).collect();
    ends.push(99);
    Arc::new(GuideSet {
        built_unix_ms: 0,
        built: Instant::now(),
        cycle_ms: 0,
        cycle_cpu_ms: None,
        market_wait_ticks: None,
        money_catalog: MoneyView::default(),
        training_catalog: TrainingView::default(),
        money_bands: ends.iter().map(|end| (*end, MoneyView { level: Some(*end), rows: vec![money_line()], ..MoneyView::default() })).collect(),
        training_bands: ends.iter().map(|end| (*end, TrainingView { level: Some(*end), rows: rows.clone(), gaps: Vec::new() })).collect(),
        quotes: HashMap::new(),
        stats: Value::Null,
    })
}

pub(crate) fn deps_with(set: Arc<GuideSet>) -> crate::brain_deps::BrainDeps {
    crate::brain_deps::BrainDeps { guides: Some(set), ..crate::brain_deps::BrainDeps::with_market(None) }
}

/// Live snapshot: `coins` in the bank, skills at the given levels.
pub(crate) fn live(coins: i64, levels: &[(&str, u8)]) -> Value {
    let coin = lifescape_gamedata::objs_by_name("coins").into_iter().next().expect("coins");
    let skills = levels
        .iter()
        .map(|(name, level)| {
            let id = lifescape_sdk::provenance::skill_id(name).expect("skill") as i64;
            let xp = lifescape_gamedata::xp::xp_for_level(u32::from(*level)).unwrap() / 10;
            object(vec![("id", Value::Int(id)), ("xp", Value::Int(xp)), ("level", Value::Int(i64::from(*level)))])
        })
        .collect();
    object(vec![
        ("skills", Value::Arr(skills)),
        ("bank", Value::Arr(vec![object(vec![("id", Value::Int(coin.obj_id as i64)), ("name", str_value("Coins")), ("count", Value::Int(coins))])])),
    ])
}

pub(crate) fn stone(target: Target, progress: (i64, i64)) -> Milestone {
    Milestone { id: "m1".to_string(), label: String::new(), target, status: MilestoneStatus::Pending, progress, blocked_count: 0, origin: "ladder".to_string() }
}

pub(crate) fn life_of(kind: &str, groups: &[&str], ironman: bool, stones: Vec<Milestone>, origin: Option<&str>) -> Life {
    let ambition = Ambition {
        kind: kind.to_string(),
        label: kind.to_string(),
        groups: groups.iter().map(|group| group.to_string()).collect(),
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
        account: "spend_test_bot".to_string(),
        created_at: 0,
        seed: 3,
        profile: Profile::new(ironman, 0.5, 0.5, 3, Archetype::Producer),
        goal: GoalKind::MakeMoney,
        nodes: Vec::new(),
        engagement: None,
        active: None,
        history: Vec::new(),
        ambition: Some(ambition),
        goal_origin: origin.map(str::to_string),
        memory: Default::default(),
    }
}

/// Firemaking logs (0.5 coin per XP) and cooked fish (2 coins per XP, slower).
pub(crate) fn consumer_lines() -> Vec<TrainingRow> {
    vec![
        row("firemaking", "fire:logs", Supply::Market, 60_000.0, 30_000.0),
        row("firemaking", "fire:logs", Supply::Autonomous, 20_000.0, 0.0),
        row("cooking", "cook:shrimps", Supply::Market, 40_000.0, 80_000.0),
    ]
}

fn miner(origin: Option<&str>) -> Life {
    life_of("miner", &["mining"], false, vec![stone(Target::Level { skill: "mining".to_string(), level: 80 }, (70, 80))], origin)
}

/// The existing-state case: a gatherer holding 7 M coins, no spend goal
/// ever drawn, draws one at its next draw, a MARKET line, its climb
/// fitting the surplus.
#[test]
fn a_rich_gatherer_draws_a_spend_goal_at_its_next_draw() {
    let deps = deps_with(guide(consumer_lines()));
    let life = miner(Some("m1"));
    let snapshot = live(7_000_000, &[("firemaking", 1), ("cooking", 1), ("mining", 70)]);
    let (goal, origin) = spend_goal_for(&life, &snapshot, &deps).expect("a spend goal");
    assert_eq!(origin, "spend:firemaking", "the fastest market line");
    let GoalKind::MaxSkills { skills, level } = goal else { panic!("a level goal") };
    assert_eq!(skills, vec!["firemaking".to_string()]);
    assert!(level > 1 && level <= 11, "level {level}");
}

#[test]
fn the_target_level_fits_the_surplus() {
    let deps = deps_with(guide(consumer_lines()));
    // ~83 XP of level 1 -> 2 at 0.5 coin: a few thousand coins carry a few levels only.
    let snapshot = live(2_000, &[("firemaking", 1), ("cooking", 1)]);
    let life = miner(Some("m1"));
    let Some((GoalKind::MaxSkills { level, .. }, _)) = spend_goal_for(&life, &snapshot, &deps) else { panic!("a small goal") };
    let xp = lifescape_gamedata::xp::xp_for_level(u32::from(level)).unwrap() as f64 / 10.0 - lifescape_gamedata::xp::xp_for_level(1).unwrap() as f64 / 10.0;
    assert!(xp * 0.5 <= 2_000.0, "{level}: {} coins", xp * 0.5);
}

#[test]
fn a_broke_smith_a_ironman_and_a_bot_just_after_a_spend_goal_draw_nothing() {
    let mut lines = consumer_lines();
    lines.push(row("smithing", "smith:steel_bar", Supply::Market, 30_000.0, 90_000.0));
    let deps = deps_with(guide(lines));
    let smith = life_of("smith", &["smithing", "mining"], false, vec![stone(Target::Level { skill: "smithing".to_string(), level: 70 }, (60, 70))], Some("m1"));
    let snapshot = live(300_000, &[("firemaking", 1), ("cooking", 1), ("smithing", 60)]);
    assert!(spend_goal_for(&smith, &snapshot, &deps).is_none(), "the smith's own climb needs the coins first");
    let ironman = life_of("miner", &["mining"], true, Vec::new(), None);
    assert!(spend_goal_for(&ironman, &live(7_000_000, &[("firemaking", 1)]), &deps).is_none(), "ironman never uses the market");
    let after = miner(Some("spend:firemaking"));
    assert!(spend_goal_for(&after, &live(7_000_000, &[("firemaking", 1)]), &deps).is_none(), "back to the ambition first");
}

#[test]
fn the_ambition_skill_is_left_to_the_ambition() {
    let deps = deps_with(guide(consumer_lines()));
    let cook = life_of("cook", &["cooking", "fishing"], false, Vec::new(), None);
    let snapshot = live(7_000_000, &[("firemaking", 1), ("cooking", 1)]);
    let (_, origin) = spend_goal_for(&cook, &snapshot, &deps).expect("a spend goal");
    assert_eq!(origin, "spend:firemaking");
    let firemaker = life_of("firemaker", &["firemaking", "woodcutting"], false, Vec::new(), None);
    let (_, origin) = spend_goal_for(&firemaker, &snapshot, &deps).expect("a spend goal");
    assert_eq!(origin, "spend:cooking", "never the ambition's own skill");
}

/// Live 2026-11-24: gem cutting (600 000 coins for one level) won the
/// spend goal because its coins weighed nothing. A faster line 50 times
/// dearer loses to the cheap abundant one under the normal score, and the
/// cheap line carries the budget further.
#[test]
fn a_spend_goal_takes_the_cheap_line_not_the_dear_fast_one() {
    let lines = vec![row("firemaking", "fire:oak_logs", Supply::Market, 60_000.0, 30_000.0), row("firemaking", "fire:willow_logs", Supply::Market, 90_000.0, 1_500_000.0)];
    let deps = deps_with(guide(lines));
    let snapshot = live(30_000, &[("firemaking", 30)]);
    let life = miner(Some("m1"));
    let Some((GoalKind::MaxSkills { level, .. }, origin)) = spend_goal_for(&life, &snapshot, &deps) else { panic!("a spend goal") };
    assert_eq!(origin, "spend:firemaking");
    assert_eq!(level, 30 + lifescape_planner::spend_goal::SPEND_MAX_LEVELS, "the cheap line carries the surplus the full ten levels (the dear one would stop far short)");
}

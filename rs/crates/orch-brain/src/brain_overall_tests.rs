//! The overall bot's draw and review, brain side (user 2026-11-24): the
//! direct climb, the spend goal, the lot given back when it stops paying.
//! The market lots themselves are weighed by the planner's pure rules
//! (`overall_goal_tests`); here the guide alone serves the lines.

use lifescape_planner::guide_model::Supply;
use lifescape_planner::{GoalKind, HistoryEntry, Life, NodeKind};

use super::{draw_goal, is_overall, review_goal};
use crate::brain_spend::tests::{deps_with, guide, life_of, live, row};

fn overall(account: &str) -> Life {
    let mut life = life_of("overall", &[], false, Vec::new(), None);
    life.account = account.to_string();
    life
}

/// Every overall skill at 99 but `rest`.
fn levels_with(rest: &[(&'static str, u8)]) -> Vec<(&'static str, u8)> {
    let mut levels: Vec<(&'static str, u8)> = lifescape_planner::OVERALL_SKILLS.iter().map(|skill| (*skill, 99u8)).collect();
    for (skill, level) in rest {
        levels.iter_mut().find(|(name, _)| name == skill).unwrap().1 = *level;
    }
    levels
}

fn direct_lines() -> Vec<lifescape_planner::guide_model::TrainingRow> {
    vec![row("crafting", "craft:leather", Supply::Autonomous, 60_000.0, 0.0), row("mining", "mine:iron", Supply::Autonomous, 60_000.0, 0.0)]
}

#[test]
fn an_overall_bot_below_99_draws_the_cheapest_level_climb() {
    let deps = deps_with(guide(direct_lines()));
    let life = overall("overall_climb_bot");
    assert!(is_overall(&life));
    let snapshot = live(0, &levels_with(&[("crafting", 40), ("mining", 60)]));
    let (goal, origin) = draw_goal(&life, &snapshot, &deps).expect("a climb");
    assert_eq!(origin, "overall:climb");
    assert_eq!(goal, GoalKind::MaxSkills { skills: vec!["crafting".to_string()], level: 50 }, "the cheapest next level, not a random skill");
}

#[test]
fn coins_are_spent_when_the_bought_line_climbs_faster_than_the_direct_one() {
    let mut lines = direct_lines();
    lines.push(row("firemaking", "fire:logs", Supply::Market, 600_000.0, 30_000.0));
    let deps = deps_with(guide(lines));
    let life = overall("overall_spend_bot");
    let snapshot = live(7_000_000, &levels_with(&[("crafting", 40), ("mining", 60), ("firemaking", 30)]));
    let (_, origin) = draw_goal(&life, &snapshot, &deps).expect("a draw");
    assert_eq!(origin, "spend:firemaking", "ten times faster levels, bought");
    // The same coins buy a SLOWER line: the direct climb wins.
    let mut slow = direct_lines();
    slow.push(row("firemaking", "fire:logs", Supply::Market, 3_000.0, 1_500.0));
    let (_, origin) = draw_goal(&life, &snapshot, &deps_with(guide(slow))).expect("a draw");
    assert_eq!(origin, "overall:climb");
}

#[test]
fn at_all_99_the_draw_keeps_to_xp_and_names_no_level_goal() {
    let deps = deps_with(guide(direct_lines()));
    let life = overall("overall_xp_bot");
    let snapshot = live(0, &levels_with(&[]));
    assert!(draw_goal(&life, &snapshot, &deps).is_none(), "no level to climb: the XP goal has no node kind, the planner follows");
}

#[test]
fn other_ambitions_are_untouched() {
    let deps = deps_with(guide(direct_lines()));
    let miner = life_of("miner", &["mining"], false, Vec::new(), None);
    assert!(!is_overall(&miner));
    assert!(draw_goal(&miner, &live(0, &levels_with(&[("crafting", 40)])), &deps).is_none());
}

fn entry(outcome: &str) -> HistoryEntry {
    HistoryEntry { node: "goal".to_string(), started: 0, ended: 0, outcome: outcome.to_string() }
}

/// An overall bot working a lot toward `rune_axe` (a production goal).
fn toward(account: &str) -> Life {
    let mut life = overall(account);
    life.goal = GoalKind::Produce { item: "rune_axe".to_string(), count: 5 };
    life.goal_origin = Some("bid:rune_axe".to_string());
    life.history = vec![entry("next:produce 5 rune_axe (bid:rune_axe)"), entry("overall:toward:rune_axe")];
    life.nodes = lifescape_planner::expand_goal(&life.goal, &life.profile);
    life
}

#[test]
fn a_toward_goal_whose_lot_no_longer_pays_is_given_back_and_the_bot_returns_to_the_levels() {
    let deps = deps_with(guide(direct_lines()));
    let mut life = toward("overall_review_bot");
    let snapshot = live(0, &levels_with(&[("crafting", 40), ("mining", 60)]));
    // No market book holds the lot any more: it pays nothing, the climb wins.
    assert!(review_goal(&mut life, &snapshot, &deps));
    assert_eq!(life.goal, GoalKind::MaxSkills { skills: vec!["crafting".to_string()], level: 50 });
    assert_eq!(life.goal_origin.as_deref(), Some("overall:climb"));
    assert!(life.history.iter().any(|row| row.outcome == "overall:abandoned:rune_axe"));
    assert!(life.nodes.iter().all(|node| !matches!(&node.kind, NodeKind::ObtainItems { item, .. } if item == "rune_axe") || node.status == lifescape_planner::NodeStatus::Abandoned || node.status == lifescape_planner::NodeStatus::Done));
    // Throttled: the next idle pick does not weigh again.
    assert!(!review_goal(&mut life, &snapshot, &deps));
}

#[test]
fn the_review_leaves_a_climb_a_busy_bot_and_other_ambitions_alone() {
    let deps = deps_with(guide(direct_lines()));
    let snapshot = live(0, &levels_with(&[("crafting", 40)]));
    let mut climbing = overall("overall_review_climb_bot");
    climbing.goal_origin = Some("overall:climb".to_string());
    assert!(!review_goal(&mut climbing, &snapshot, &deps));
    let mut busy = toward("overall_review_busy_bot");
    busy.active = Some("n1".to_string());
    assert!(!review_goal(&mut busy, &snapshot, &deps));
    let mut miner = toward("overall_review_miner");
    miner.ambition.as_mut().unwrap().kind = "miner".to_string();
    assert!(!review_goal(&mut miner, &snapshot, &deps));
}

/// A goal of the old rule (2026-11-25: Zezima's `ranged 50`, no origin).
fn legacy(account: &str) -> Life {
    let mut life = overall(account);
    life.goal = GoalKind::MaxSkills { skills: vec!["ranged".to_string()], level: 50 };
    life.goal_origin = None;
    life.history = vec![entry("next:max ranged 50")];
    life.nodes = lifescape_planner::expand_goal(&life.goal, &life.profile);
    life
}

/// A running spend goal on firemaking up to 40.
fn spending(account: &str) -> Life {
    let mut life = overall(account);
    life.goal = GoalKind::MaxSkills { skills: vec!["firemaking".to_string()], level: 40 };
    life.goal_origin = Some("spend:firemaking".to_string());
    life.history = vec![entry("next:max firemaking 40 (spend:firemaking)")];
    life.nodes = lifescape_planner::expand_goal(&life.goal, &life.profile);
    life
}

#[test]
fn a_goal_the_overall_draw_does_not_produce_is_redrawn_once() {
    let deps = deps_with(guide(direct_lines()));
    let mut life = legacy("overall_legacy_bot");
    let snapshot = live(0, &levels_with(&[("crafting", 40), ("mining", 60), ("ranged", 44)]));
    assert!(review_goal(&mut life, &snapshot, &deps));
    assert_eq!(life.goal_origin.as_deref(), Some("overall:climb"), "the overall draw picked the next goal");
    assert!(life.history.iter().any(|row| row.outcome.starts_with("overall:abandoned:legacy:")));
    // Once: the new goal is a climb, never re-weighed.
    assert!(!review_goal(&mut life, &snapshot, &deps));
}

#[test]
fn a_legacy_goal_is_kept_when_the_overall_draw_has_no_climb_to_offer() {
    let deps = deps_with(guide(direct_lines()));
    let mut life = legacy("overall_legacy_xp_bot");
    let snapshot = live(0, &levels_with(&[]));
    assert!(!review_goal(&mut life, &snapshot, &deps), "all 99: the planner's own result follows, no bounce");
    assert_eq!(life.goal_origin, None);
}

#[test]
fn a_spend_goal_is_given_back_when_the_direct_climb_beats_it_and_kept_otherwise() {
    let snapshot = live(7_000_000, &levels_with(&[("crafting", 40), ("mining", 60), ("firemaking", 30)]));
    // Bought line ten times faster than the direct ones: kept.
    let mut fast = direct_lines();
    fast.push(row("firemaking", "fire:logs", Supply::Market, 600_000.0, 30_000.0));
    let mut kept = spending("overall_spend_kept_bot");
    assert!(!review_goal(&mut kept, &snapshot, &deps_with(guide(fast))));
    assert_eq!(kept.goal_origin.as_deref(), Some("spend:firemaking"));
    // The price rose, the bought line is slower than the direct climb: back to the levels.
    let mut slow = direct_lines();
    slow.push(row("firemaking", "fire:logs", Supply::Market, 3_000.0, 1_500.0));
    let mut beaten = spending("overall_spend_beaten_bot");
    assert!(review_goal(&mut beaten, &snapshot, &deps_with(guide(slow))));
    assert_eq!(beaten.goal_origin.as_deref(), Some("overall:climb"));
    assert!(beaten.history.iter().any(|row| row.outcome == "overall:abandoned:spend:firemaking"));
}

#[test]
fn a_climb_goal_is_never_re_weighed() {
    let deps = deps_with(guide(direct_lines()));
    let snapshot = live(0, &levels_with(&[("crafting", 40), ("mining", 60)]));
    let mut life = overall("overall_climb_kept_bot");
    life.goal = GoalKind::MaxSkills { skills: vec!["mining".to_string()], level: 65 };
    life.goal_origin = Some("overall:climb".to_string());
    life.history = vec![entry("next:max mining 65 (overall:climb)")];
    assert!(!review_goal(&mut life, &snapshot, &deps));
    assert_eq!(life.goal_origin.as_deref(), Some("overall:climb"));
    assert_eq!(life.history.len(), 1);
}

#[test]
fn the_first_review_comes_a_review_period_after_the_draw() {
    let deps = deps_with(guide(direct_lines()));
    let snapshot = live(0, &levels_with(&[("crafting", 40), ("mining", 60), ("ranged", 44)]));
    let mut life = legacy("overall_stamped_bot");
    // What `decide` does when it chooses a lot or a spend goal.
    super::stamp_review(&life.account);
    assert!(!review_goal(&mut life, &snapshot, &deps), "no review at the very next idle pick");
    assert_eq!(life.goal_origin, None);
    // Past the period the review runs.
    super::reviews().lock().unwrap().insert(life.account.clone(), 0);
    assert!(review_goal(&mut life, &snapshot, &deps));
}

#[test]
fn a_lot_held_without_a_market_is_weighed_as_unmakeable_not_skipped() {
    // No market: `held_lot` has nothing to price, the lot pays nothing and the climb wins.
    let deps = deps_with(guide(direct_lines()));
    let life = toward("overall_held_lot_bot");
    let snapshot = live(0, &levels_with(&[("crafting", 40), ("mining", 60)]));
    assert!(crate::brain_bids::held_lot(&life, &snapshot, "rune_axe", &deps).is_none());
}

/// A runecraft line (the fastest of all) needing `talisman`.
fn rune_line_needing(talisman: &str) -> lifescape_planner::guide_model::TrainingRow {
    let mut line = row("runecraft", "runecraft:waterrune", Supply::Market, 600_000.0, 0.0);
    line.prereqs.tools = vec![talisman.to_string()];
    line
}

/// User 2026-11-25 (live: `market order for N water_talisman unfilled`, 15
/// stuck goals): no shop sells a water talisman and no ask rests on the
/// book, so the overall climb never counts the runecraft line (it would
/// wait on a buy nobody fills, then be drawn again: a supply stuck bans no
/// skill); it falls to the skill the bot can work.
#[test]
fn the_overall_climb_skips_a_line_whose_tool_nobody_sells() {
    let mut lines = direct_lines();
    lines.push(rune_line_needing("water_talisman"));
    let deps = deps_with(guide(lines));
    let life = overall("overall_talisman_bot");
    let snapshot = live(0, &levels_with(&[("crafting", 40), ("mining", 60), ("runecraft", 49)]));
    let (goal, origin) = draw_goal(&life, &snapshot, &deps).expect("a climb");
    assert_eq!(origin, "overall:climb");
    assert_eq!(goal, GoalKind::MaxSkills { skills: vec!["crafting".to_string()], level: 50 }, "never the runecraft line waiting on an unsold talisman");
}

/// The same line is counted once an ask rests on the book (a tool bought
/// now is a step of the line).
#[test]
fn the_overall_climb_counts_a_line_whose_tool_rests_on_the_book() {
    let mut lines = direct_lines();
    lines.push(rune_line_needing("water_talisman"));
    let mut set = guide(lines);
    std::sync::Arc::get_mut(&mut set).expect("unshared").quotes.insert("water_talisman".to_string(), lifescape_planner::guide_model::Quote { asks: vec![(5.0, 5.0)], ..Default::default() });
    let deps = deps_with(set);
    let life = overall("overall_talisman_book_bot");
    let snapshot = live(0, &levels_with(&[("crafting", 40), ("mining", 60), ("runecraft", 49)]));
    let (goal, _) = draw_goal(&life, &snapshot, &deps).expect("a climb");
    assert_eq!(goal, GoalKind::MaxSkills { skills: vec!["runecraft".to_string()], level: 55 });
}

/// A method the bot cooled never launches: the overall climb does not
/// count it either (the training pick drops it, so the draw would loop).
#[test]
fn the_overall_climb_skips_a_cooled_method() {
    let mut lines = direct_lines();
    lines.push(row("runecraft", "runecraft:airrune", Supply::Market, 600_000.0, 0.0));
    let deps = deps_with(guide(lines));
    let mut life = overall("overall_cooled_bot");
    let snapshot = live(0, &levels_with(&[("crafting", 40), ("mining", 60), ("runecraft", 49)]));
    let (goal, _) = draw_goal(&life, &snapshot, &deps).expect("a climb");
    assert_eq!(goal, GoalKind::MaxSkills { skills: vec!["runecraft".to_string()], level: 55 }, "uncooled: the fast line wins");
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|span| span.as_secs() as i64).unwrap_or(0);
    life.history.push(HistoryEntry {
        node: lifescape_planner::cooldown::COOL_NODE.to_string(),
        started: now,
        ended: now,
        outcome: lifescape_planner::cooldown::cool_entry("runecraft:airrune", 6000, "blocked"),
    });
    let (goal, _) = draw_goal(&life, &snapshot, &deps).expect("a climb");
    assert_eq!(goal, GoalKind::MaxSkills { skills: vec!["crafting".to_string()], level: 50 });
}

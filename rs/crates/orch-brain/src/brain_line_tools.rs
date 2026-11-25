//! Tools a bot keeps because they open a BETTER line of a skill it trains
//! (user 2026-11-24, « oui »): live, Zezima sold body talismans to an NPC
//! shop while it trained runecraft on air runes, though the body line is
//! faster. The janitor and the surplus pass keep, for every skill the bot
//! trains or may train (its ambition's open milestones, its goal, its open
//! climbs, a spend goal's skills), the held tools of every line of the
//! training guide that beats what the bot works with now.
//!
//! Data-driven: the guide rows' tool requirements (`Prereqs::tools`), the
//! same judgement and score as the pick (`brain_train::class_for`,
//! `train_score`); no hand list.

use lifescape_json::Value;
use lifescape_planner::guide_feasible::BotState;
use lifescape_planner::guide_model::TrainingRow;
use lifescape_planner::train_score::{rank_classed, Classed};
use lifescape_planner::{GoalKind, Life, NodeKind, NodeStatus};

/// Skills the bot trains or may train.
pub(crate) fn trained_skills(life: &Life) -> Vec<String> {
    let mut skills: Vec<String> = Vec::new();
    if let GoalKind::MaxSkills { skills: goal, .. } = &life.goal {
        skills.extend(goal.iter().cloned());
    }
    for node in life.nodes.iter().filter(|node| !matches!(node.status, NodeStatus::Done | NodeStatus::Abandoned)) {
        if let NodeKind::ReachLevel { skill, .. } = &node.kind {
            skills.push(skill.clone());
        }
    }
    if let Some(ambition) = &life.ambition {
        for stone in ambition.milestones.iter().filter(|stone| lifescape_planner::ambition::drawable(stone)) {
            match &stone.target {
                lifescape_planner::ambition::Target::Level { skill, .. } | lifescape_planner::ambition::Target::Produce { skill, .. } => skills.push(skill.clone()),
                _ => {}
            }
        }
    }
    // A spend goal may draw any consumer skill.
    if lifescape_planner::spend_goal::may_draw(life) {
        skills.extend(lifescape_planner::spend_goal::SPEND_SKILLS.iter().map(|skill| skill.to_string()));
    }
    skills.sort();
    skills.dedup();
    skills
}

/// The tools of the lines (of ONE skill) that beat the best line the bot
/// works now: the lines the bot can take (`class_for`), scored like the
/// pick, whose score is at most the best line needing no tool it lacks
/// (that line's own tools included); with no such line, every line in
/// reach counts.
pub(crate) fn better_line_tools(lines: &[TrainingRow], life: &Life, per_coin: Option<f64>, bot: &BotState) -> Vec<String> {
    let ranked: Vec<Classed> = rank_classed(lines, &life.profile, per_coin, &|row| crate::brain_train::class_for(row, bot));
    let working_now = ranked
        .iter()
        .filter(|line| line.row.prereqs.tools.iter().all(|tool| (bot.held)(tool) >= 1.0))
        .map(|line| line.score.score)
        .min_by(f64::total_cmp);
    let mut tools: Vec<String> = ranked
        .iter()
        .filter(|line| working_now.is_none_or(|baseline| line.score.score <= baseline))
        .flat_map(|line| line.row.prereqs.tools.iter().cloned())
        .collect();
    tools.sort();
    tools.dedup();
    tools
}

/// The held names to keep off every sale (module doc): the best held
/// member of each tool family of a better line.
pub(crate) fn keep_for(life: &Life, live: &Value, deps: &crate::brain_deps::BrainDeps) -> Vec<String> {
    let Some(set) = deps.guides.clone() else { return Vec::new() };
    let levels = crate::brain_market::live_levels(live);
    let level_of = |name: &str| levels.iter().find(|(known, _)| known == name).map(|(_, level)| *level).unwrap_or(1);
    let quests = crate::brain_rescue::quests_done(life);
    let held = |item: &str| crate::brain_train::family_units(item, &|name: &str| crate::brain_ambition::live_count(live, name)) as f64;
    let asks = |item: &str| crate::brain_trade::cycle_asks(&set, item);
    let coins = crate::brain_ambition::live_count(live, "coins").max(0) as f64;
    let bot = BotState { level_of: &level_of, combat: crate::brain_plan::live_combat(live), quests_done: &quests, held: &held, coins: Some(coins), ironman: life.profile.ironman, asks: &asks };
    let per_coin = Some(1.0 / crate::brain_d17::coin_rate(&life.account).max(lifescape_planner::market_fit::MIN_COIN_RATE));
    let mut keep: Vec<String> = Vec::new();
    for skill in trained_skills(life) {
        let lines = crate::brain_train::climb_lines(&set, &skill, level_of(&skill), &quests, &[]);
        for tool in better_line_tools(&lines, life, per_coin, &bot) {
            keep.extend(lifescape_planner::tools::tool_family(&tool).into_iter().find(|member| crate::brain_ambition::live_count(live, member) > 0));
        }
    }
    keep.sort();
    keep.dedup();
    keep
}

#[cfg(test)]
#[path = "brain_line_tools_tests.rs"]
mod tests;

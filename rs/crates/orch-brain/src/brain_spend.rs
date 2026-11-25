#![forbid(unsafe_code)]
//! Wealth into skill, brain side (user decision 2026-11-24, « concernant
//! la richesse, code le 1 »; rules and order in
//! `lifescape_planner::spend_goal`): at a goal draw, a bot whose treasury
//! exceeds what its ambition still needs (and its working reserve) draws
//! a `spend:<skill>` goal that BUYS a climb in a skill burning purchasable
//! inputs, by the market line the normal training score ranks first (time
//! plus coin ticks at the bot's money line, thrift, affinity: cheap abundant
//! inputs win unless a dear line is really worth its coins). The "funded,
//! coins weigh zero" rule is the ambition's only (`score_row_funded`).
//!
//! Drawn at a goal boundary only (`brain_succession::draw_next_with`,
//! ahead of the milestone draw, `brain_draw_order`): the milestone in progress is never
//! preempted. The rule reads the live state at every draw, so an existing
//! life with coins draws it at its next draw, no migration.
//! The training of the goal keeps to the market lines
//! (`brain_train::pick_from_guide`, origin `spend:`).

use std::cell::RefCell;
use std::collections::HashMap;

use lifescape_json::Value;
use lifescape_planner::guide_feasible::BotState;
use lifescape_planner::spend_goal::{ambition_need, may_draw, plan_spend, working_reserve, SpendLine, Treasury, SPEND_PREFIX, SPEND_SKILLS};
use lifescape_planner::train_score::rank_classed_funded;
use lifescape_planner::{GoalKind, Life};

/// The fastest line of `skill` at `level` for the bot (`market_only`: the
/// lines that buy their inputs). `funded`: its coins counted as in hand
/// (the ambition's estimate, which buys first); else the normal weighing,
/// coins at the bot's time value, as the training itself will
/// (`brain_train::pick_from_guide`).
fn fastest_line(set: &crate::guides_store::GuideSet, life: &Life, bot: &BotState, sick: &dyn Fn(&str) -> bool, skill: &str, level: u8, per_coin: Option<f64>, market_only: bool, funded: bool) -> Option<SpendLine> {
    let lines: Vec<_> = crate::brain_train::climb_lines(set, skill, level, bot.quests_done, &[])
        .into_iter()
        .filter(|row| !sick(&row.method))
        .filter(|row| !market_only || row.supply == lifescape_planner::guide_model::Supply::Market)
        .collect();
    let ranked = rank_classed_funded(&lines, &life.profile, per_coin, &|row| crate::brain_train::class_for(row, bot), &|_| funded);
    // Lines feasible now (class 0) first: the spend goal never waits on a tool.
    let line = ranked.iter().filter(|line| line.class == 0).min_by(|left, right| left.score.score.total_cmp(&right.score.score))?;
    Some(SpendLine { method: line.row.method.clone(), cost_per_xp: line.row.coins_per_xp, score: line.score.score, ticks_per_xp: if line.row.xp_6000 > 0.0 { lifescape_planner::guide_model::WINDOW_TICKS / line.row.xp_6000 } else { f64::INFINITY } })
}

/// The live reads a spend or overall draw weighs lines with: the coins
/// held, the live levels and the memoised fastest line of a skill at a
/// level `(skill, level, market_only, funded)`.
pub(crate) struct Lines<'a> {
    pub coins: i64,
    pub level_of: &'a dyn Fn(&str) -> u8,
    pub line: &'a dyn Fn(&str, u8, bool, bool) -> Option<SpendLine>,
}

/// Runs `use_lines` over the bot's lines; `None` without guides.
pub(crate) fn with_lines<R>(life: &Life, live: &Value, deps: &crate::brain_deps::BrainDeps, use_lines: impl FnOnce(&Lines) -> R) -> Option<R> {
    let coins = crate::brain_ambition::live_count(live, "coins");
    let set = deps.guides.clone()?;
    let levels = crate::brain_market::live_levels(live);
    let level_of = |name: &str| levels.iter().find(|(known, _)| known == name).map(|(_, level)| *level).unwrap_or(1);
    let quests = crate::brain_rescue::quests_done(life);
    // The same judgement as the training pick (`brain_train::fill_ctx`):
    // holdings free of the market locks, tier family counted, and the
    // methods that never launch now (quarantine, the bot's cooldowns) out.
    // Without it the overall climb counted a line the pick then dropped
    // (live 2026-11-25: runecraft drawn, pick class 2 on an unsold talisman).
    let locks = crate::brain_locks::locked_items_in(deps.market.as_deref(), &life.account);
    let free_of = |item: &str| crate::brain_locks::free_count(crate::brain_ambition::live_count(live, item), crate::brain_locks::locked_in(&locks, item));
    let held = |item: &str| crate::brain_train::family_units(item, &free_of) as f64;
    let quarantined = crate::method_health::quarantined();
    let cooled = crate::brain_cool::active(life);
    let sick = |method: &str| quarantined.iter().any(|known| known == method) || lifescape_planner::cooldown::method_cooled(&cooled, method);
    let asks = |item: &str| crate::brain_trade::cycle_asks(&set, item);
    let bot = BotState { level_of: &level_of, combat: crate::brain_plan::live_combat(live), quests_done: &quests, held: &held, coins: Some(coins as f64), ironman: false, asks: &asks };
    let per_coin = Some(1.0 / crate::brain_d17::coin_rate(&life.account).max(lifescape_planner::market_fit::MIN_COIN_RATE));
    let memo: RefCell<HashMap<(String, u8, bool, bool), Option<SpendLine>>> = RefCell::new(HashMap::new());
    let line = |skill: &str, level: u8, market_only: bool, funded: bool| {
        let key = (skill.to_string(), level, market_only, funded);
        if let Some(known) = memo.borrow().get(&key) {
            return known.clone();
        }
        let found = fastest_line(&set, life, &bot, &sick, skill, level, per_coin, market_only, funded);
        memo.borrow_mut().insert(key, found.clone());
        found
    };
    Some(use_lines(&Lines { coins, level_of: &level_of, line: &line }))
}

/// The treasury of a bot: coins held, the ambition's need (its level
/// milestones priced by their fastest line, bought when it is faster),
/// the working reserve of its own income.
fn treasury_of(life: &Life, coins: i64, cost: &dyn Fn(&str, u8, u8) -> f64, produce: &dyn Fn(&str, i64) -> f64) -> Treasury {
    Treasury { coins, ambition_need: ambition_need(life, cost, produce), reserve: working_reserve(crate::brain_d17::coin_rate(&life.account)) }
}

/// A spend plan with the treasury it was drawn from.
pub(crate) struct SpendDraw {
    pub plan: lifescape_planner::spend_goal::SpendPlan,
    pub treasury: Treasury,
    pub coins: i64,
}

/// The spend plan of a draw, `None` when the bot may not draw one, holds
/// no surplus or no skill gains a level. No log, no side effect.
pub(crate) fn spend_plan_for(life: &Life, live: &Value, deps: &crate::brain_deps::BrainDeps) -> Option<SpendDraw> {
    if !may_draw(life) {
        return None;
    }
    with_lines(life, live, deps, |lines| plan_with(life, live, deps, lines)).flatten()
}

fn plan_with(life: &Life, live: &Value, deps: &crate::brain_deps::BrainDeps, lines: &Lines) -> Option<SpendDraw> {
    let coins = lines.coins;
    if coins <= 0 {
        return None;
    }
    let level_of = lines.level_of;
    // The ambition's climbs, bought when buying is faster: their coins
    // are the ambition's, deducted from the surplus.
    let climb_cost = |skill: &str, from: u8, to: u8| -> f64 {
        (from..to)
            .map(|at| {
                let step_xp = (lifescape_gamedata::xp::xp_for_level(u32::from(at) + 1).unwrap_or(0) - lifescape_gamedata::xp::xp_for_level(u32::from(at)).unwrap_or(0)) as f64 / 10.0;
                step_xp * (lines.line)(skill, at, false, true).map(|found| found.cost_per_xp.max(0.0)).unwrap_or(0.0)
            })
            .sum()
    };
    // Its production milestones: what making the units left costs.
    let to_make: Vec<(String, i64)> = life
        .ambition
        .as_ref()
        .map(|ambition| {
            ambition
                .milestones
                .iter()
                .filter(|stone| stone.status != lifescape_planner::MilestoneStatus::Done)
                .filter_map(|stone| match &stone.target {
                    lifescape_planner::Target::Produce { item, count, .. } => Some((item.clone(), (*count - stone.progress.0).max(0))),
                    _ => None,
                })
                .filter(|(_, units)| *units > 0)
                .collect()
        })
        .unwrap_or_default();
    let unit_costs = crate::brain_bids::production_costs_for(life, live, &to_make, deps);
    let produce_cost = |item: &str, units: i64| unit_costs.get(item).copied().unwrap_or(0.0) * units as f64;
    let treasury = treasury_of(life, coins, &climb_cost, &produce_cost);
    let surplus = treasury.surplus();
    if surplus <= 0 {
        return None;
    }
    let ambition_skills: Vec<&str> = life.ambition.as_ref().map(|ambition| ambition.groups.iter().flat_map(|group| lifescape_planner::ambition_catalog::group_skills(group)).collect()).unwrap_or_default();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|span| span.as_secs() as i64).unwrap_or(0);
    let banned = lifescape_planner::banned_skills(&life.history, &|stamp| crate::brain_stuck::seconds_to_ticks(now - stamp));
    let skills: Vec<&str> = SPEND_SKILLS.iter().copied().filter(|skill| !ambition_skills.contains(skill) && !banned.iter().any(|name| name == skill)).collect();
    let plan = plan_spend(surplus, &skills, level_of, &|skill, level| (lines.line)(skill, level, true, false))?;
    Some(SpendDraw { plan, treasury, coins })
}

/// The goal and origin of a spend plan.
pub(crate) fn spend_goal_of(draw: &SpendDraw) -> (GoalKind, String) {
    (GoalKind::MaxSkills { skills: vec![draw.plan.skill.clone()], level: draw.plan.target }, format!("{SPEND_PREFIX}{}", draw.plan.skill))
}

/// The spend goal of a draw, `None` when the bot may not draw one, holds
/// no surplus or no skill gains a level. Logs one line per draw.
pub(crate) fn spend_goal_for(life: &Life, live: &Value, deps: &crate::brain_deps::BrainDeps) -> Option<(GoalKind, String)> {
    let draw = spend_plan_for(life, live, deps)?;
    let SpendDraw { plan, treasury, coins } = &draw;
    let surplus = treasury.surplus();
    crate::logln!(
        "brain {}: spend goal {} {}->{} by {}: {coins} coins held, ambition needs {}, reserve {}, surplus {surplus}, climb estimated {} coins",
        life.account,
        plan.skill,
        plan.from,
        plan.target,
        plan.method,
        treasury.ambition_need,
        treasury.reserve,
        plan.cost
    );
    Some(spend_goal_of(&draw))
}

#[cfg(test)]
#[path = "brain_spend_tests.rs"]
pub(crate) mod tests;

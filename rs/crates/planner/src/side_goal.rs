//! Side goals (user rule "aucun bot inactif", decision D-SIDE in
//! `docs/decisions.md`, 2026-11-13). When every open milestone of a bot's
//! ambition trains a banned skill, the bot works a TEMPORARY goal instead
//! of idling until the ban runs out; the ambition and its milestones are
//! never touched:
//! 1. the heaviest paying demand (`DemandItem::margin` > 0) the bot can
//!    make now with skills that are not banned (levels met, quota not
//!    already held) → `GoalKind::Produce`, origin `side:demand:<item>`;
//! 2. else a money goal (`GoalKind::MakeMoney`, origin `side:money`) whose
//!    resolution is steered off the banned skills (`steer_off_bans`).
//!
//! The origin names no milestone, so the close folds into nothing and the
//! next draw goes back to the ambition as soon as a milestone is drawable
//! again. Nothing possible: `None`, the caller keeps its typed reason.
//! Pure: levels, bans, demand and holdings come in as arguments.

use crate::ambition_catalog::{group_of_skill, method_skill, DemandItem};
use crate::combat::SitePick;
use crate::expand::{method_feasible, ReadyCtx};
use crate::model::{GoalKind, Node};

/// Prefix of a side goal's origin (`life.goal_origin`).
pub const SIDE_PREFIX: &str = "side:";
/// Skills the money methods train (`resolve_obtain::money_methods`:
/// gathering tiers, sheep shearing, melee spots).
const MONEY_SKILLS: [&str; 5] = ["fishing", "woodcutting", "mining", "crafting", "attack"];

/// True when `skill` is banned now: the skill itself, or any melee stat
/// for a melee stat (melee is ONE group: a fight trains them all).
pub fn skill_banned(skill: &str, avoid: &[String]) -> bool {
    let group = group_of_skill(skill);
    avoid.iter().any(|banned| banned == skill || (group == Some("melee") && group_of_skill(banned) == Some("melee")))
}

/// True when a method trains a banned skill (`market:make`, unknown
/// methods: never).
pub fn method_banned(method: &str, avoid: &[String]) -> bool {
    method_skill(method).is_some_and(|skill| skill_banned(skill, avoid))
}

/// The side goal for a bot whose open milestones are all banned:
/// `(goal, origin)`, or `None` when nothing is workable. `ironman` skips
/// the market demand (Iron never sells).
pub fn side_goal(level_of: &dyn Fn(&str) -> u8, avoid: &[String], demand: &[DemandItem], held_of: &dyn Fn(&str) -> i64, ironman: bool) -> Option<(GoalKind, String)> {
    side_goal_with(level_of, avoid, demand, held_of, ironman, &|_| false, &|_| true)
}

/// True when serving a demand beats the bot's own time (2026-11-21: a
/// gem bid with no inputs always showed a positive margin, and ~20 bots
/// farmed uncut gems at 0.02 coins per tick): the margin of a unit times
/// the units one tick of the best way yields must reach what a tick of
/// the bot's time is worth (`coin_rate`, floored at
/// `market_fit::MIN_COIN_RATE` like `bid_response::preempts`). A value
/// comparison, no floor on prices, no item list.
pub fn pays_its_way(margin_per_unit: f64, units_per_tick: f64, coin_rate: f64) -> bool {
    margin_per_unit.is_finite() && units_per_tick.is_finite() && margin_per_unit * units_per_tick >= coin_rate.max(crate::market_fit::MIN_COIN_RATE)
}

/// `side_goal` knowing which methods never launch for this bot now
/// (`sick`: quarantined fleet-wide or cooled for it, plan P2): a demand
/// whose every production leg is sick is never drawn (live 2026-11-17:
/// "produce leather" drawn 1 723 times while `tan:cow_hide` sat in
/// quarantine, draw -> stuck -> draw every 1-50 s).
pub fn side_goal_with(
    level_of: &dyn Fn(&str) -> u8,
    avoid: &[String],
    demand: &[DemandItem],
    held_of: &dyn Fn(&str) -> i64,
    ironman: bool,
    sick: &dyn Fn(&str) -> bool,
    pays: &dyn Fn(&DemandItem) -> bool,
) -> Option<(GoalKind, String)> {
    if !ironman {
        let mut best: Option<&DemandItem> = None;
        for wanted in demand.iter().filter(|entry| entry.unmet > 0 && entry.weight > 0.0 && entry.margin.is_some_and(|margin| margin > 0.0)) {
            if held_of(&wanted.item) >= wanted.unmet.clamp(5, 100) || !goal_feasible(&wanted.item, level_of, avoid, sick) || !pays(wanted) {
                continue;
            }
            if best.is_none_or(|known| wanted.weight > known.weight) {
                best = Some(wanted);
            }
        }
        if let Some(wanted) = best {
            let goal = GoalKind::Produce { item: wanted.item.clone(), count: wanted.unmet.clamp(5, 100) };
            return Some((goal, format!("{SIDE_PREFIX}demand:{}", wanted.item)));
        }
    }
    // A non-Iron always has money work: its window works through a ban
    // when every money method is banned (`steer_for_work`, no idle bot).
    let money_open = !ironman || MONEY_SKILLS.iter().any(|skill| !skill_banned(skill, avoid));
    money_open.then(|| (GoalKind::MakeMoney, format!("{SIDE_PREFIX}money")))
}

/// The bot can make `item` now (plan P2's `goal_feasible`): its quota's
/// ban skill (first production leg's skill, `goals::goal_skills`) is free
/// and some production leg that is not `sick` (quarantined, cooled) has
/// its skill gate met by an unbanned skill (or has none).
pub fn goal_feasible(item: &str, level_of: &dyn Fn(&str) -> u8, avoid: &[String], sick: &dyn Fn(&str) -> bool) -> bool {
    let goal_skills = crate::goals::goal_skills(&GoalKind::Produce { item: item.to_string(), count: 1 });
    if goal_skills.iter().any(|skill| skill_banned(skill, avoid)) {
        return false;
    }
    let legs: Vec<crate::obtain_legs::ProductionLeg> = crate::obtain_legs::production_legs(item).into_iter().filter(|leg| !sick(&leg.method)).collect();
    let gated: Vec<&(String, i64)> = legs.iter().filter_map(|leg| leg.skill.as_ref()).collect();
    if gated.is_empty() {
        return !legs.is_empty();
    }
    // A skilled way exists: the bot must meet one (a stray drop leg of
    // a level-15 ore is no side job for a level-1 miner).
    gated.iter().any(|(skill, level)| !skill_banned(skill, avoid) && i64::from(level_of(skill).max(1)) >= *level)
}

/// A resolved money (or coin) node whose method trains a banned skill
/// moves to its first ranked alternative that does not, is workable with
/// the bot's tools and has a safe site. `Ok(false)`: nothing to steer;
/// `Ok(true)`: steered; `Err`: every workable method is banned (the brain
/// waits, typed, never launches through a ban).
pub fn steer_off_bans(node: &mut Node, ctx: &ReadyCtx, avoid: &[String]) -> Result<bool, String> {
    let Some(locked) = node.method.clone() else { return Ok(false) };
    if avoid.is_empty() || !method_banned(&locked, avoid) {
        return Ok(false);
    }
    // A trade lot (R5) is never a steering target (its lot sizes on its
    // own lock); steered away from one, the node drops its lot and the
    // block on its purchases.
    let candidates: Vec<String> = node.alternatives.iter().map(|alt| alt.method.clone()).filter(|method| !crate::trade_craft::is_trade(method)).collect();
    if crate::trade_craft::is_trade(&locked) {
        node.batch = 0;
        if matches!(node.status, crate::model::NodeStatus::Blocked { .. }) {
            node.status = crate::model::NodeStatus::Ready;
        }
    }
    for method in candidates {
        if method_banned(&method, avoid) || !method_feasible(&method, ctx) {
            continue;
        }
        match crate::combat::pick_site_for(&method, ctx) {
            SitePick::Anywhere => {
                node.method = Some(method);
                node.site = None;
                node.toll = false;
                node.boat = false;
                return Ok(true);
            }
            SitePick::At(site) => {
                node.method = Some(method);
                node.site = Some(site);
                node.toll = false;
                node.boat = false;
                return Ok(true);
            }
            SitePick::Tolled(site) => {
                node.method = Some(method);
                node.site = Some(site);
                node.toll = true;
                node.boat = false;
                return Ok(true);
            }
            SitePick::Boat { site, toll } => {
                node.method = Some(method);
                node.site = Some(site);
                node.toll = toll;
                node.boat = true;
                return Ok(true);
            }
            SitePick::Fare(_) | SitePick::Needs(_) | SitePick::Access(..) | SitePick::Cooled | SitePick::Full => continue,
        }
    }
    Err(format!("every workable money method trains a banned skill ({})", avoid.join(",")))
}

/// How a money window was steered (`steer_for_work`).
#[derive(Debug, Clone, PartialEq)]
pub enum WorkSteer {
    /// Off every ban (`true`: moved from the locked method).
    OffBans(bool),
    /// Every workable method trains a banned skill: the best ranked one
    /// works through the ban on this skill (a ban never idles a bot,
    /// user rule 2026-11-14 "aucun bot inactif").
    ThroughBan(String),
}

/// Steering of a money window that must run (filler, coin target, side
/// money goal): off the bans when any workable method allows it; else
/// through the ban of the best ranked workable method, never through
/// `strict` (fillers that just failed: the same failure again is no
/// work). `Err` only when nothing outside `strict` is workable at all.
/// Live 2026-11-14 (george_97, t01, bd23dqpq…): "every workable money
/// method trains a banned skill (strength)" left bots idle on a parked
/// buy for the whole ban.
pub fn steer_for_work(node: &mut Node, ctx: &ReadyCtx, banned: &[String], strict: &[String]) -> Result<WorkSteer, String> {
    let mut avoid: Vec<String> = banned.to_vec();
    avoid.extend(strict.iter().filter(|skill| !banned.contains(skill)).cloned());
    let mut off = node.clone();
    let refusal = match steer_off_bans(&mut off, ctx, &avoid) {
        Ok(moved) => {
            // A ban is avoided while the way off it earns about what the
            // way through it earns (the draw's own band, `guide_pick::
            // in_band`); a way off that pays far less (2026-11-25: a
            // ground pickup at 0.04 coins/tick instead of a banned ore at
            // 2) loses to working through the ban: the same measured
            // coins per tick as every other money choice.
            if moved {
                let mut through = node.clone();
                if steer_off_bans(&mut through, ctx, strict).is_ok() {
                    let skill = through.method.as_deref().and_then(method_skill).filter(|skill| skill_banned(skill, banned)).map(str::to_string);
                    let worth = |method: &Option<String>| method.as_deref().map_or(0.0, |method| profit_of_alternative(node, method));
                    if let Some(skill) = skill {
                        if !crate::guide_pick::in_band(worth(&off.method), worth(&through.method)) {
                            *node = through;
                            return Ok(WorkSteer::ThroughBan(skill));
                        }
                    }
                }
            }
            *node = off;
            return Ok(WorkSteer::OffBans(moved));
        }
        Err(reason) => reason,
    };
    match steer_off_bans(node, ctx, strict) {
        Ok(_) => {
            let skill = node.method.as_deref().and_then(method_skill).filter(|skill| skill_banned(skill, banned));
            match skill {
                Some(skill) => Ok(WorkSteer::ThroughBan(skill.to_string())),
                None => Ok(WorkSteer::OffBans(true)),
            }
        }
        Err(_) => Err(refusal),
    }
}

/// Profit per 6000 ticks a node's ranked alternative carries (its
/// `est_ticks` inverts `money_pick::est_ticks`: 6000 = nothing known or
/// earned), 0 for a method the node does not rank.
fn profit_of_alternative(node: &Node, method: &str) -> f64 {
    node.alternatives.iter().find(|alt| alt.method == method).map_or(0.0, |alt| (6000.0 * 1000.0 / alt.est_ticks.max(1) as f64 - 1000.0).max(0.0))
}

#[cfg(test)]
#[path = "side_goal_tests.rs"]
mod tests;

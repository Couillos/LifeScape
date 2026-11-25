//! Wealth into skill (user decision 2026-11-24, « concernant la richesse,
//! code le 1 »; « il doit acheter en prio pour son ambition »).
//!
//! Live 2026-11-24: the fleet held 131 M coins (+16 to 24 M a day), the
//! rich ones being gatherers whose ambition skill burns nothing buyable
//! (runecrafters, miners), while firemaking, cooking, magic stayed at
//! level 1 to 30. A real player makes money with a lucrative method then
//! burns it in a skill, because buying the inputs beats farming them.
//!
//! Strict order of spending:
//! 1. THE AMBITION FIRST. The treasury funds the ambition's own climbs
//!    before anything else: a training tranche whose purchases the coins
//!    in hand cover weighs its time alone (`tranche_funded`,
//!    `train_score::score_row_funded`), so the ambition buys instead of
//!    farming whenever buying is faster. What it will spend that way is
//!    counted in `ambition_need`.
//! 2. THEN THE SPEND GOAL: what is left (`Treasury::surplus`) buys a
//!    climb in another skill that burns purchasable inputs
//!    (`SPEND_SKILLS`), by a MARKET training line, drawn at a goal
//!    boundary only (the draw, never mid-milestone: ambition before
//!    market), one spend goal at a time (`may_draw`: the goal after a
//!    spend goal is the ambition's). Origin `spend:<skill>`.
//!
//! No price band: the only limits are the training score (time) and the
//! treasury. Pure: the brain reads the guide and the live state.

use crate::ambition::{MilestoneStatus, Target};
use crate::guide_model::WINDOW_TICKS;
use crate::model::Life;

/// Prefix of a spend goal's origin (`spend:<skill>`).
pub const SPEND_PREFIX: &str = "spend:";

/// Skills of F2P that destroy purchasable inputs, which a market
/// training line buys: prayer (bones), firemaking (logs), cooking (raw
/// fish and meat), magic (runes), ranged (arrows), smithing (bars),
/// crafting (leather, gems, thread). Runecraft is no sink (it makes the
/// runes from the essence) and the gatherers consume nothing. A skill
/// is drawn only where the guide holds a market line for it.
pub const SPEND_SKILLS: [&str; 7] = ["prayer", "firemaking", "cooking", "magic", "ranged", "smithing", "crafting"];

/// Most levels one spend goal climbs: bounds the time away from the
/// ambition (the next goal is the ambition's; a left-over surplus is
/// spent at a later boundary).
pub const SPEND_MAX_LEVELS: u8 = 10;

/// Working reserve, in windows of the bot's own income: one guide window
/// (`WINDOW_TICKS`, 6000 ticks) of what its work earns per tick. The
/// only constant of the surplus: the treasury keeps what the bot
/// re-earns in one window, scaled by its own measured rate (a bot that
/// earns nothing keeps nothing: its coins are all it has, and the
/// ambition's need is already deducted).
pub const WORKING_RESERVE_WINDOWS: f64 = 1.0;

/// True for a spend goal's origin.
pub fn is_spend_origin(origin: Option<&str>) -> bool {
    origin.is_some_and(|origin| origin.starts_with(SPEND_PREFIX))
}

/// A tranche of `level` (up to the end of its band) is funded when the
/// treasury covers its purchases: coins per XP (`TrainingRow::
/// coins_per_xp`, ≤ 0 earns) times the XP of the tranche. `None` coins
/// (not judged): never funded.
pub fn tranche_funded(coins_per_xp: f64, level: u8, coins: Option<f64>) -> bool {
    let Some(coins) = coins else { return false };
    coins_per_xp > 0.0 && coins_per_xp * crate::guide_training::xp_to_band_end(level) <= coins
}

/// Coins held, what the ambition still needs, the working reserve.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Treasury {
    pub coins: i64,
    pub ambition_need: i64,
    pub reserve: i64,
}

impl Treasury {
    /// What the spend goal may use: never negative.
    pub fn surplus(&self) -> i64 {
        self.coins.saturating_sub(self.ambition_need).saturating_sub(self.reserve).max(0)
    }
}

/// Working reserve of a bot earning `coin_rate` coins per tick.
pub fn working_reserve(coin_rate: f64) -> i64 {
    (coin_rate.max(0.0) * WINDOW_TICKS * WORKING_RESERVE_WINDOWS).round() as i64
}

/// Coins the ambition's open milestones still need: a coin target holds
/// its amount; a level milestone costs `climb_cost(skill, from, to)` (the
/// purchases of its fastest line, 0 when it buys nothing); a production
/// milestone costs `produce_cost(item, units left)` (making the units,
/// the bot's time included: the brain's own `production_cost`, a
/// conservative figure); an equipment milestone is priced at its launch.
pub fn ambition_need(life: &Life, climb_cost: &dyn Fn(&str, u8, u8) -> f64, produce_cost: &dyn Fn(&str, i64) -> f64) -> i64 {
    let Some(ambition) = life.ambition.as_ref() else { return 0 };
    ambition
        .milestones
        .iter()
        .filter(|stone| stone.status != MilestoneStatus::Done)
        .map(|stone| match &stone.target {
            Target::Coins { amount } => *amount,
            Target::Level { skill, level } => {
                let from = u8::try_from(stone.progress.0.clamp(1, 99)).unwrap_or(1);
                if from >= *level {
                    0
                } else {
                    climb_cost(skill, from, *level).max(0.0).round() as i64
                }
            }
            Target::Produce { item, count, .. } => {
                let remaining = (*count - stone.progress.0).max(0);
                if remaining == 0 {
                    0
                } else {
                    produce_cost(item, remaining).max(0.0).round() as i64
                }
            }
            Target::Equip { .. } => 0,
        })
        .fold(0i64, i64::saturating_add)
}

/// True when the latest goal drawn was a spend goal. `life.goal_origin`
/// cannot say it: the goal's close takes the origin (`on_goal_closed`),
/// so at the next draw it is already gone (live 2026-11-24, luke_hill:
/// three spend goals back to back). The history keeps it: a goal drawn
/// with an origin of its own is written `next:<label> (<origin>)`.
pub fn last_goal_was_spend(life: &Life) -> bool {
    if is_spend_origin(life.goal_origin.as_deref()) {
        return true;
    }
    life.history
        .iter()
        .rev()
        .find(|entry| entry.node == "goal" && entry.outcome.starts_with("next:"))
        .is_some_and(|entry| entry.outcome.ends_with(')') && entry.outcome.contains(&format!(" ({SPEND_PREFIX}")))
}

/// Whether the bot may draw a spend goal now: never an Ironman, never
/// right after a spend goal, whatever ended it (done, stuck, given back):
/// one at a time, then the ambition's goal.
pub fn may_draw(life: &Life) -> bool {
    !life.profile.ironman && !last_goal_was_spend(life)
}

/// The market line of a skill at a level, as the training score sees it
/// for a funded bot.
#[derive(Debug, Clone, PartialEq)]
pub struct SpendLine {
    pub method: String,
    pub cost_per_xp: f64,
    /// Score per XP (lower wins): time plus the coins' time.
    pub score: f64,
    /// The line's own ticks per XP, coins left out (the overall bot's
    /// time of a bought training, `overall_goal`).
    pub ticks_per_xp: f64,
}

/// A spend plan: skill, level to reach, what the climb is estimated to
/// cost.
#[derive(Debug, Clone, PartialEq)]
pub struct SpendPlan {
    pub skill: String,
    pub from: u8,
    pub target: u8,
    pub method: String,
    pub cost: i64,
    pub score: f64,
    pub ticks_per_xp: f64,
}

/// The spend goal `surplus` buys: for each of `skills`, the levels its
/// market line (`line_at`, read at each level) carries the surplus from
/// `level_of`, up to 99 and `SPEND_MAX_LEVELS`; the skill whose first
/// line scores best wins (more levels on a tie). `None` when no skill
/// gains a level.
pub fn plan_spend(surplus: i64, skills: &[&str], level_of: &dyn Fn(&str) -> u8, line_at: &dyn Fn(&str, u8) -> Option<SpendLine>) -> Option<SpendPlan> {
    let mut best: Option<SpendPlan> = None;
    for skill in skills {
        let from = level_of(skill);
        let Some(first) = line_at(skill, from) else { continue };
        let mut spent = 0.0;
        let mut reached = from;
        while reached < 99 && reached < from.saturating_add(SPEND_MAX_LEVELS) {
            let Some(line) = line_at(skill, reached) else { break };
            let step_xp = (lifescape_gamedata::xp::xp_for_level(u32::from(reached) + 1).unwrap_or(0) - lifescape_gamedata::xp::xp_for_level(u32::from(reached)).unwrap_or(0)) as f64 / 10.0;
            let cost = step_xp * line.cost_per_xp.max(0.0);
            if spent + cost > surplus as f64 {
                break;
            }
            spent += cost;
            reached += 1;
        }
        if reached == from {
            continue;
        }
        let plan = SpendPlan { skill: skill.to_string(), from, target: reached, method: first.method.clone(), cost: spent.round() as i64, score: first.score, ticks_per_xp: first.ticks_per_xp };
        let better = best.as_ref().is_none_or(|known| plan.score < known.score || (plan.score == known.score && plan.target - plan.from > known.target - known.from));
        if better {
            best = Some(plan);
        }
    }
    best
}

#[cfg(test)]
#[path = "spend_goal_tests.rs"]
mod tests;

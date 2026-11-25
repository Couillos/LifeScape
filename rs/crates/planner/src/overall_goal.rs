//! The overall bot's goal draw (user decision 2026-11-24): its ambition is
//! the first place of the highscores, ranked by TOTAL LEVEL then TOTAL XP,
//! so it uses the market only for shortcuts. One currency judges every way
//! of spending its time:
//!
//! - HIGHSCORE PROGRESS PER TICK: levels per tick while some skill is
//!   below 99 (`Currency::Levels`), XP per tick once every skill is 99
//!   (`Currency::Xp`).
//! - Coins are valued by what they BUY in that currency: the best
//!   purchasable (market) training line of the moment, its time to do the
//!   bought training included (`buy`). No price band, no "lucrative" bar:
//!   a lot is taken when its coins, converted, beat the direct climb.
//!
//! Candidates of a draw (the brain, `brain_overall`): (a) the direct
//! climb, the cheapest level by the guide's training lines (`direct_climb`);
//! (b) the spend goal (`spend_goal`), the held coins turned into levels;
//! (c) a market lot, (d) a lot whose skill the bot trains first (a lot with
//! a training, "toward" its activity): the coins of its lots, converted,
//! plus the levels its training gives (`lot_worth`), over the time of all
//! of it. The best rate wins, the direct climb on a tie.
//!
//! Pure: the lines (coins and ticks per XP) come in as arguments.

use crate::goals::OVERALL_SKILLS;
use crate::spend_goal::SPEND_SKILLS;

/// Origin of the direct climb.
pub const CLIMB_ORIGIN: &str = "overall:climb";
/// History tag of a market lot drawn for an overall bot (`overall:market:<item>`).
pub const MARKET_TAG: &str = "overall:market:";
/// History tag of a lot drawn with a training first (`overall:toward:<item>`).
pub const TOWARD_TAG: &str = "overall:toward:";
/// History tag of a money goal given back (`overall:abandoned:<item>`).
pub const ABANDON_TAG: &str = "overall:abandoned:";
/// Last error of the nodes of a money goal given back.
pub const ABANDON_CAUSE: &str = "overall money goal no longer beats the direct climb";

/// What the highscore counts now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Currency {
    Levels,
    Xp,
}

impl Currency {
    /// Levels while some overall skill is below 99, XP once all are 99.
    pub fn of(level_of: &dyn Fn(&str) -> u8) -> Currency {
        if OVERALL_SKILLS.iter().any(|skill| level_of(skill) < 99) {
            Currency::Levels
        } else {
            Currency::Xp
        }
    }

    pub fn unit(self) -> &'static str {
        match self {
            Currency::Levels => "levels",
            Currency::Xp => "xp",
        }
    }
}

/// A training line at a level: coins and ticks per XP (the brain's normal
/// training score, coins at the bot's time value).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Line {
    pub coins_per_xp: f64,
    pub ticks_per_xp: f64,
}

/// XP of the step from `level` to `level + 1`.
pub fn step_xp(level: u8) -> f64 {
    let at = |wanted: u32| lifescape_gamedata::xp::xp_for_level(wanted).unwrap_or(0);
    (at(u32::from(level) + 1) - at(u32::from(level))) as f64 / 10.0
}

/// The direct climb: one skill to a target level, at `ticks_per_progress`
/// (ticks per level for the next one, per XP at 99).
#[derive(Debug, Clone, PartialEq)]
pub struct Climb {
    pub skill: String,
    pub from: u8,
    pub target: u8,
    pub ticks_per_progress: f64,
}

impl Climb {
    pub fn rate(&self) -> f64 {
        if self.ticks_per_progress > 0.0 {
            1.0 / self.ticks_per_progress
        } else {
            0.0
        }
    }
}

/// The cheapest progress of the account by the guide's direct lines: the
/// skill whose next level costs the fewest ticks (levels), the fastest
/// XP line (all 99). Skills in `avoid` or without a line are left out.
pub fn direct_climb(currency: Currency, level_of: &dyn Fn(&str) -> u8, avoid: &[String], line_at: &dyn Fn(&str, u8) -> Option<Line>) -> Option<Climb> {
    let mut best: Option<Climb> = None;
    for skill in OVERALL_SKILLS {
        if avoid.iter().any(|name| name == skill) {
            continue;
        }
        let level = level_of(skill).max(1);
        let (from, target, ticks) = match currency {
            Currency::Levels if level < 99 => {
                let Some(line) = line_at(skill, level) else { continue };
                (level, ((u16::from(level) + 10) / 5 * 5).min(99) as u8, step_xp(level) * line.ticks_per_xp)
            }
            Currency::Xp if level >= 99 => {
                let Some(line) = line_at(skill, 99) else { continue };
                (99, 99, line.ticks_per_xp)
            }
            _ => continue,
        };
        if ticks <= 0.0 || !ticks.is_finite() {
            continue;
        }
        if best.as_ref().is_none_or(|known| ticks < known.ticks_per_progress) {
            best = Some(Climb { skill: skill.to_string(), from, target, ticks_per_progress: ticks });
        }
    }
    best
}

/// What coins buy: progress in purchasable skills and the time of the
/// bought training.
#[derive(Debug, Clone, PartialEq)]
pub struct Bought {
    /// The skill whose climb the coins pay first.
    pub skill: String,
    pub progress: f64,
    pub cost: f64,
    pub ticks: f64,
}

/// Most level steps one purchase prices (a bound on the walk).
const BUY_MAX_STEPS: usize = 400;

/// What `coins` buy by the market lines `buy_line`, in the skills that
/// burn purchasable inputs (`SPEND_SKILLS`): LEVELS, the cheapest next
/// step in coins first, across skills, until the coins run out (each step
/// takes its line's ticks); XP once everything is 99, the line with the
/// fewest coins per XP taking them all. `None` when nothing is bought.
pub fn buy(currency: Currency, coins: f64, level_of: &dyn Fn(&str) -> u8, buy_line: &dyn Fn(&str, u8) -> Option<Line>) -> Option<Bought> {
    if coins <= 0.0 {
        return None;
    }
    match currency {
        Currency::Levels => {
            let mut at: Vec<(&str, u8)> = SPEND_SKILLS.iter().map(|skill| (*skill, level_of(skill).max(1))).collect();
            let (mut spent, mut ticks, mut steps) = (0.0, 0.0, 0usize);
            let mut first: Option<String> = None;
            while steps < BUY_MAX_STEPS {
                let next = at
                    .iter()
                    .enumerate()
                    .filter(|(_, (_, level))| *level < 99)
                    .filter_map(|(index, (skill, level))| buy_line(skill, *level).map(|line| (index, step_xp(*level) * line.coins_per_xp.max(0.0), step_xp(*level) * line.ticks_per_xp)))
                    .min_by(|left, right| left.1.total_cmp(&right.1));
                let Some((index, cost, step_ticks)) = next else { break };
                if spent + cost > coins {
                    break;
                }
                spent += cost;
                ticks += step_ticks;
                steps += 1;
                first.get_or_insert_with(|| at[index].0.to_string());
                at[index].1 += 1;
            }
            first.map(|skill| Bought { skill, progress: steps as f64, cost: spent, ticks })
        }
        Currency::Xp => SPEND_SKILLS
            .iter()
            .filter_map(|skill| buy_line(skill, 99).filter(|line| line.coins_per_xp > 0.0).map(|line| (*skill, line)))
            .min_by(|left, right| left.1.coins_per_xp.total_cmp(&right.1.coins_per_xp))
            .map(|(skill, line)| {
                let xp = coins / line.coins_per_xp;
                Bought { skill: skill.to_string(), progress: xp, cost: coins, ticks: xp * line.ticks_per_xp }
            }),
    }
}

/// A market lot as the bid answer weighed it: the coins one lot nets, its
/// ticks, the training it needs first (skill, live level, level needed),
/// and how many lots the training serves.
#[derive(Debug, Clone, PartialEq)]
pub struct Lot {
    pub net_coins: f64,
    pub ticks: f64,
    pub train: Vec<(String, u8, u8)>,
    pub repeats: f64,
}

/// What a way of spending time makes, in the currency.
#[derive(Debug, Clone, PartialEq)]
pub struct Worth {
    pub progress: f64,
    pub ticks: f64,
    /// Coins the lot nets (all its repeats), converted by `buy`.
    pub coins: f64,
    /// What the coins buy, when they buy anything.
    pub bought: Option<Bought>,
}

impl Worth {
    pub fn rate(&self) -> f64 {
        if self.ticks > 0.0 {
            self.progress / self.ticks
        } else {
            0.0
        }
    }
}

/// Worth of a lot: the levels its training gives (priced at the direct
/// lines: the detour's time counts), plus what the coins of its repeats
/// buy, over the time of the training, the lots and the bought training.
/// `None` when a line of the training is missing (cannot be weighed).
pub fn lot_worth(currency: Currency, lot: &Lot, level_of: &dyn Fn(&str) -> u8, direct_line: &dyn Fn(&str, u8) -> Option<Line>, buy_line: &dyn Fn(&str, u8) -> Option<Line>) -> Option<Worth> {
    let (mut progress, mut ticks) = (0.0, 0.0);
    for (skill, from, to) in &lot.train {
        if !OVERALL_SKILLS.contains(&skill.as_str()) {
            continue;
        }
        for level in *from..*to {
            let line = direct_line(skill, level)?;
            ticks += step_xp(level) * line.ticks_per_xp;
            if currency == Currency::Levels {
                progress += 1.0;
            }
        }
    }
    let repeats = lot.repeats.max(1.0);
    let coins = (lot.net_coins * repeats).max(0.0);
    ticks += lot.ticks * repeats;
    let bought = buy(currency, coins, level_of, buy_line);
    if let Some(found) = &bought {
        progress += found.progress;
        ticks += found.ticks;
    }
    Some(Worth { progress, ticks, coins, bought })
}

/// Worth of a spend goal (`spend_goal::SpendPlan`): the levels it climbs
/// over the time of its line. `None` at all-99 (no level to buy).
pub fn spend_worth(currency: Currency, from: u8, target: u8, ticks_per_xp: f64) -> Option<Worth> {
    if currency != Currency::Levels || target <= from {
        return None;
    }
    let ticks: f64 = (from..target).map(|level| step_xp(level) * ticks_per_xp).sum();
    Some(Worth { progress: f64::from(target - from), ticks, coins: 0.0, bought: None })
}

/// The index of the best rate among `rates`, the FIRST on a tie (the
/// direct climb is listed first and wins ties); `None` when empty or no
/// rate is positive.
pub fn best_rate(rates: &[f64]) -> Option<usize> {
    let mut best: Option<usize> = None;
    for (index, rate) in rates.iter().enumerate() {
        if *rate > 0.0 && best.is_none_or(|known| *rate > rates[known]) {
            best = Some(index);
        }
    }
    best
}

/// True for a goal origin or history outcome of an overall money draw.
pub fn is_money_tag(text: &str) -> bool {
    text.starts_with(MARKET_TAG) || text.starts_with(TOWARD_TAG)
}

/// The item of the latest money tag of the current goal: the history of an
/// overall bot holds `overall:market:<item>` / `overall:toward:<item>`
/// right after the `next:` entry of its goal. `None` when the latest goal
/// carries none (a climb, a spend goal) or the tag was given back.
pub fn current_money_item(history: &[crate::model::HistoryEntry]) -> Option<(bool, String)> {
    for entry in history.iter().rev().filter(|entry| entry.node == "goal") {
        if let Some(item) = entry.outcome.strip_prefix(TOWARD_TAG) {
            return Some((true, item.to_string()));
        }
        if let Some(item) = entry.outcome.strip_prefix(MARKET_TAG) {
            return Some((false, item.to_string()));
        }
        if entry.outcome.starts_with(crate::ambition_review::NEXT_TAG) || entry.outcome.starts_with(ABANDON_TAG) || entry.outcome.starts_with(crate::goals::DONE_TAG) || entry.outcome.starts_with(crate::goals::STUCK_TAG) {
            return None;
        }
    }
    None
}

#[cfg(test)]
#[path = "overall_goal_tests.rs"]
mod tests;

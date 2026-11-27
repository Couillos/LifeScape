//! Melee activity: best F2P spot for the level, best banked gear,
//! banked food. The queue loop only: spot picking, death tally and the
//! kill loop live in `kit::fight`, gear in `kit::gear`, survival in
//! `kit::survival`. Stop conditions come from `kit::cycle` (count and
//! budget polls at the top of every queue turn).

#![forbid(unsafe_code)]

use lifescape_gamedata as knowledge;
use lifescape_sdk::Bot;

use crate::kit::cycle::{exit_code, poll_stop, CycleState};
use crate::kit::survival::check_events;
use crate::ScriptResult;

/// Melee farmer: `melee [spot ...|ladder] [--kills N] [--ticks N] [--no-bank]`.
pub fn run_melee(bot: &mut Bot, args: &[String]) -> ScriptResult {
    let spec = crate::kit::cycle::parse_cli("melee", args)?;
    let spots = spec.resource.clone();
    let no_bank = spec.no_bank;
    crate::kit::toll::arm_fares(bot, spec.allow_paid, spec.allow_boat, spec.site)?;
    bot.allow_shop = spec.allow_shop;
    // The brain's site anchors the hunt (`kit::foes::ranked_clusters`);
    // never one a previous run left on the session's Bot.
    crate::kit::fight::arm_fight(bot, &spec);
    // The session's Bot outlives one run: a ranged or magic run before
    // this one left its style behind. Melee scores, plans and attacks
    // melee (no bow, no quiver refill).
    bot.combat_style = "melee".to_string();
    crate::kit::survival::wait_pack_streamed(bot)?;
    let target = bot.world.ticks + 60;
    while bot.world.ticks < target && (!bot.world.stats.contains_key(&0) || !bot.world.stats.contains_key(&3)) {
        bot.pump(5)?;
    }
    check_events(bot)?;
    if spots.len() == 1 && spots[0] == crate::kit::ladder::LADDER_KEY {
        return crate::kit::ladder_hunt::run_ladder(bot, &spec, no_bank, "melee");
    }
    let picked: Vec<knowledge::combat_spots::CombatSpot> = {
        let named = crate::kit::fight::named_spots(&spots)?;
        if named.is_empty() {
            vec![crate::kit::fight::auto_spot(bot)]
        } else {
            named
        }
    };
    bot.log(&format!("melee={} spots={}", crate::kit::gear::melee_level(bot), picked.iter().map(|spot| spot.key).collect::<Vec<_>>().join(",")));
    // Deaths re-pick, never identically: the killer spot is excluded for
    // the run (one death hunts the fallback or the next picked spot, two
    // consecutive deaths fail typed). Kills and bank trips reset the
    // streak: only back-to-back deaths with no progress between are fatal.
    let mut queue = picked;
    let mut tally = crate::kit::survival::DeathTally::fresh();
    // Auto mode (no explicit spot): the pick is a suggestion, never an
    // order. Unpaid and across the toll fence, it re-picks walkable
    // instead of ending the run idle; explicit picks keep the Usage.
    let auto = spots.is_empty();
    let mut state = CycleState::begin(bot, &spec);
    let (keys, mut worked): (Vec<&str>, bool) = (queue.iter().map(|spot| spot.key).collect(), false);
    while !queue.is_empty() {
        if let Some(stop) = poll_stop(bot, &state, &spec) {
            return exit_code(stop);
        }
        let next = queue.iter().position(|queued| !tally.excludes(queued.key));
        let Some(next) = next else {
            bot.warn("all remaining spots excluded after deaths, stopping");
            break;
        };
        let spot = queue.remove(next);
        bot.log(&format!("=== {} ===", spot.key));
        bot.intend(&format!("melee at {}", spot.key));
        // Remaining kills under the quantity target (0 = unlimited, as
        // the fight loop reads it); the budget poll above caps ticks.
        // Ordered spots follow the food rule (`kit::ladder::ordered_plan`).
        let (remaining, plan) = (spec.targets.count.map(|want| want.saturating_sub(state.units())).unwrap_or(0), crate::kit::ladder::ordered_plan(bot, spot.key).until(&spec).want(state.want_goal(bot, &spec)));
        let (total, died, banked) = match crate::kit::fight::run_spot_with(bot, &spot, &plan, remaining, spec.budget_max_ticks, no_bank) {
            // An ordered spot behind the toll without `toll`: a typed access
            // gap the brain funds or routes, never a Usage.
            Err(crate::ScriptError::Usage(detail)) if !auto && detail.contains("toll fence") => return Err(crate::kit::survival::ordered_spot_tolled(bot, spot.key, &detail)),
            Err(crate::ScriptError::Usage(detail)) if auto && detail.contains("toll fence") => {
                if !tally.excludes(spot.key) {
                    tally.exclude(spot.key);
                }
                match crate::kit::fight::fallback_spot(bot, &spot, tally.excluded()) {
                    Some(fallback) => {
                        bot.warn(&format!("{} across the toll fence, falling back to {}", spot.key, fallback.key));
                        queue.insert(0, fallback);
                        continue;
                    }
                    None => return Err(crate::ScriptError::Usage(detail)),
                }
            }
            other => other?,
        };
        state.add_units(total);
        worked |= total > 0 || banked || died;
        if let Some(stop) = poll_stop(bot, &state, &spec) {
            return exit_code(stop);
        }
        if total > 0 || banked {
            tally.note_progress();
        }
        bot.log(&format!("ok {} killed {total}", spot.key));
        if !died {
            continue;
        }
        tally.note_death(spot.key, bot.world.ticks);
        if tally.fatal() {
            return Err(crate::kit::survival::danger_error(spot.key, tally.deaths()));
        }
        // A risk camp (ice camps, demons; user 2026-11-20): the death is
        // its price, the bot re-gears at the bank and goes back, until the
        // camp's guard trips (`DeathTally::note_death`).
        if crate::kit::survival::takes_back(bot, &tally, spot.key) { queue.insert(0, spot); continue; }
        if queue.iter().any(|queued| !tally.excludes(queued.key)) {
            bot.warn(&format!("{} killed us, re-picking without it", spot.key));
            continue;
        }
        // The brain's spot is an order: never swap it for a "safer" one
        // (a drop farm must stay on the dropper). Bank, report typed.
        if !auto {
            return Err(crate::kit::survival::ordered_spot_lost(bot, spot.key, tally.deaths(), no_bank)?);
        }
        match crate::kit::fight::fallback_spot(bot, &spot, tally.excluded()) {
            Some(fallback) => {
                bot.warn(&format!("{} killed us, falling back to {}", spot.key, fallback.key));
                queue.insert(0, fallback);
            }
            None => {
                if !no_bank {
                    crate::kit::gear::prepare_at_bank(bot)?;
                }
                bot.warn(&format!("{} killed us, nothing safer on foot: banked and stopping", spot.key));
                break;
            }
        }
    }
    // Nothing killed, banked or lost: no cluster was ever reached. Never
    // a 0-tick goal_reached the brain relaunches at once.
    // Without an objective the end of the loop is a window, never a goal
    // (P15: `goal_reached` read short by the brain, attack banned).
    if worked { Ok(crate::kit::cycle::ended_code(bot, &state, &spec)) } else { Err(crate::kit::hunt::nothing_hunted_error(bot, "melee", &keys)) }
}

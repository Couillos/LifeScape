//! Fight: target acquisition and the kill loop. Moved out of the
//! melee script: the attack itself, the wait for the death, the style
//! rotation (pressed through `kit::style`), eating (`kit::survival`),
//! re-wearing (`kit::gear`) and looting (the combat module until the
//! loot brick lands).

#![forbid(unsafe_code)]

use lifescape_gamedata as knowledge;
use lifescape_sdk::waits::wait_ticks;
use lifescape_sdk::Bot;

use crate::kit::gear::{current_weapon_category, melee_level, rewear};
use crate::kit::style::{combat_xp, controlled_button, current_skill, melee_stat, next_style, set_style, weakest_melee};
use crate::kit::survival::{bank_stocks_food, food_count, max_hitpoints};
use crate::kit::spots::{attack_nearest, BLOCKED_BAN_TICKS, DOOR_BAN_TICKS};
use crate::kit::pack::free_slots;
use crate::kit::survival::{check_events, hitpoints};
use crate::kit::bans::BanSet;
use crate::kit::ammo::{resolve as resolve_weapon_refusal, weapon_refusal, AmmoFix};
use crate::kit::strike::{attack_npc, foe_refusal, reattack_due, reattack_ticks, FoeRefusal};
use crate::ScriptError;

// The hunt (clusters, bank trips, budgets) lives in `kit::hunt` (rule 4).
pub use crate::kit::hunt::{budget_left, level_reached, run_spot, run_spot_with, HuntPlan};

/// True when the fight started since the click: xp flowing, hp taken,
/// or the target animating (its attack anim streams — ours never does,
/// and no positive "you're fighting" message exists server-side, all
/// combat lines are refusals). Pure so the loop stays thin; the caller
/// owns the snapshots and the re-click throttle. Ready for smithing-
/// style loops too: any started-loop-vs-dead-click verdict.

/// Per-run fight knobs from the brain's command line: its site (the
/// hunt's anchor) and the drops not worth their pickup ticks at the
/// bot's rate (plan marché M5, `--skip-loot`).
pub fn arm_fight(bot: &mut Bot, spec: &crate::kit::cycle::TaskSpec) {
    bot.assigned_site = spec.site;
    bot.loot_skip = spec.skip_loot.iter().cloned().collect();
}

/// Spots named on the CLI. An unknown key is a contract error (`Usage`):
/// the old silent drop sent every `chicken_lumbridge` run to the auto
/// pick (goblins, cows) where fresh bots died 11-18 times per run.
pub fn named_spots(keys: &[String]) -> Result<Vec<knowledge::combat_spots::CombatSpot>, ScriptError> {
    let unknown: Vec<&String> = keys.iter().filter(|key| knowledge::combat_spots::by_key(key).is_none()).collect();
    if !unknown.is_empty() {
        return Err(ScriptError::Usage(format!("unknown combat spot {unknown:?}")));
    }
    Ok(keys.iter().filter_map(|key| knowledge::combat_spots::by_key(key)).collect())
}

pub fn fight_engaged(
    xp_now: i64,
    xp_at_click: i64,
    hp_now: u8,
    hp_before: u8,
    anim_now: Option<u16>,
    anim_at_click: Option<u16>,
) -> bool {
    xp_now != xp_at_click || hp_now < hp_before || anim_now != anim_at_click
}


/// No combat xp and no steps for this long while the foe lives: not
/// fighting (fence, stale slot, single-way block). ~35 s at the measured
/// ~5.6 ticks/s; a real engagement lands xp within seconds of contact.
const FIGHT_STALL_TICKS: u64 = 200;

/// Cold-click budget: consecutive attack clicks thrown from an adjacent
/// tile that produced no engagement evidence (no xp, no hp taken, target
/// anim unchanged) before the target is declared unstartable (ban +
/// repick, same as the stall path). Our own chasing steps reset the
/// stall window, so silent clicks alone never escalated: t02 live,
/// woman3 slot 785 ate ~40 silent clicks over ~250t, then rode KILL_CAP
/// to 970t alive with 0 kills. 40 clicks ≈ one stall window at the 5t
/// re-click throttle.
const MAX_COLD_CLICKS: u32 = 40;

/// True once the cold-click budget is spent: ban and repick.
fn cold_clicks_spent(cold: u32) -> bool {
    cold >= MAX_COLD_CLICKS
}

/// One foe never holds the bot longer than this, xp trickle or not: a normal
/// goblin kill costs <= ~600 ticks all-in (t01 live: kills 1-6), so 900 is
/// 1.5x headroom. The 12-minute goblin 810 grind (xp flowing, nothing dying)
/// is by definition a bad use of time on an axe rush.
const KILL_CAP_TICKS: u64 = 900;


/// Deaths make the fight return instead of resuming the killer spot: the
/// caller re-picks excluding it (one death) or fails typed (two in a row).
/// Returns (kills, bank trip wanted, death seen). `food_required`
/// (ladder spots that bite): out of food means back to the bank, at
/// once when the eat line is reached with nothing to eat.
pub fn fight(
    bot: &mut Bot,
    spot: &knowledge::combat_spots::CombatSpot,
    target: (i32, i32),
    kills_limit: u32,
    ticks_limit: u64,
    no_bank: bool,
    food_required: bool,
    stop: crate::kit::hunt::HuntStop,
) -> Result<(u32, bool, bool), ScriptError> {
    let mut kills = 0u32;
    let started = bot.world.ticks;
    let mut target_npc: Option<u16> = None;
    // Last tile the target was seen on: its drop (bones included) lands
    // there on death, after the slot already left the NPC list.
    let mut foe_tile = (bot.world.x, bot.world.z);
    let mut last_attack = 0u64;
    let mut last_event_check = bot.world.ticks;
    let foe_max_hit = crate::kit::meals::foe_max_hit(spot.npc_names);
    let mut prev_hp = hitpoints(bot);
    let mut fighting = false;
    let mut acquire_xp = combat_xp(bot);
    let mut acquire_anim: Option<u16> = None;
    let mut seen_msgs = bot.world.messages.len();
    let mut unreachable: BanSet = BanSet::new();
    let mut progress_at = bot.world.ticks;
    let mut progress_xp = combat_xp(bot);
    let mut progress_pos = (bot.world.x, bot.world.z);
    let mut engaged_at = bot.world.ticks;
    let mut attempts = 0u32;
    let mut cold_clicks = 0u32;
    // The foe the opening debuff went to (`kit::foe_curse`): one cast per foe.
    let mut cursed_foe: Option<u16> = None;
    let mut rune_gap_logged = false;
    // Controlled (all three at once) when the wielded category offers it,
    // else the weakest skill right now: unarmed has no controlled entry.
    let mut style: String = if controlled_button(&current_weapon_category(bot)).is_some() {
        "controlled".to_string()
    } else {
        weakest_melee(bot).to_string()
    };
    let confirmed = set_style(bot, &style)?;
    bot.log(&format!(
        "style {style} (atk={} str={} def={}) live={} confirmed={confirmed}",
        melee_stat(bot, "attack"),
        melee_stat(bot, "strength"),
        melee_stat(bot, "defence"),
        current_skill(bot, &style),
    ));
    // One line per hunt: which flank we hold (or that no gate is mapped
    // yet, so the per-pick filter stays off and crossings stay possible).
    match crate::kit::bank::toll_gate_x(bot) {
        Some(line) => bot.log(&format!("toll fence line {line}, hunting the {} flank", if lifescape_gamedata::toll::behind(i64::from(bot.world.x), i64::from(bot.world.z), i64::from(bot.world.level)) { "Al Kharid" } else { "toll-free" })),
        None => bot.log("toll fence: no gates mapped, cross-fence picks unfiltered"),
    }
    loop {
        if ticks_limit > 0 && bot.world.ticks.saturating_sub(started) >= ticks_limit {
            break;
        }
        if kills_limit > 0 && kills >= kills_limit {
            break;
        }
        // `--level` or `--want` goal met: stop between foes (never walking
        // away from one that is hitting us), at most one kill past the
        // level-up or the drop that meets the order (looted right after
        // the kill) instead of the rest of the budget (up to 18 000 ticks).
        if target_npc.is_none() && stop.reached(bot) {
            bot.log(&format!("goal reached (level {:?}, want {:?}) after {kills} kills, stopping the fight", stop.level, stop.want));
            break;
        }
        bot.pump(2)?;
        if bot.world.ticks.saturating_sub(last_event_check) >= 25 {
            last_event_check = bot.world.ticks;
            check_events(bot)?;
        }
        let hp = hitpoints(bot);
        if hp == 0 {
            bot.intend("dead, waiting for respawn");
            let target = bot.world.ticks + 40;
            while bot.world.ticks < target && hitpoints(bot) == 0 {
                bot.pump(5)?;
            }
            // Death drops the pack: re-wear from what survived, pack only,
            // never a buy loop. Then stop: the caller re-picks excluding
            // this spot (or fails typed on the second death in a row) —
            // walking straight back here is the death loop (t02 live:
            // warriors -> Lumbridge -> warriors on foot, forever).
            rewear(bot, "death")?;
            bot.warn(&format!("died at {} respawned at {}", spot.key, lifescape_sdk::logline::pos_lxz(bot.position())));
            return Ok((kills, false, true));
        }
        // Meal turn (`kit::meals`): eat at max minus the best held heal
        // without waste, the biggest heal under the emergency line (two
        // foe max hits). Emergency with nothing edible on a spot that
        // bites: leave the foe for the bank (the hunt blocks typed if the
        // bank is dry). Base max hitpoints, never the highest seen.
        if crate::kit::meals::fight_meal(bot, foe_max_hit)? == crate::kit::meals::Meal::Starving && food_required {
            let max_hp = max_hitpoints(bot);
            bot.warn(&format!("out of food at hp {hp}/{max_hp} on {}, back to the bank", spot.key));
            return Ok((kills, true, false));
        }
        if let Some(slot) = target_npc {
            if let Some(foe) = bot.world.npcs.get(&slot) {
                foe_tile = (foe.x, foe.z);
                // One foe never holds the bot past the cap, xp trickle or
                // not: ban, step toward it (door-aware), repick. A target at
                // 1 hp retried after the ban expiry, nothing is lost.
                if bot.world.ticks.saturating_sub(engaged_at) >= KILL_CAP_TICKS {
                    let (foe_x, foe_z) =
                        bot.world.npcs.get(&slot).map(|npc| (npc.x, npc.z)).unwrap_or((bot.world.x, bot.world.z));
                    bot.warn(&format!("target {slot} alive {}t, moving on", bot.world.ticks.saturating_sub(engaged_at)));
                    unreachable.ban_for((foe_x, foe_z), bot.world.ticks, BLOCKED_BAN_TICKS);
                    let _ = bot.approach_npc(slot, 60);
                    target_npc = None;
                    attempts = 0;
                    progress_at = bot.world.ticks;
                    continue;
                }
                // Server refusals (player_combat.rs2 player_in_combat_check)
                // or unreachable foe: repick instead of spamming the same
                // click every 5 ticks forever (t01 baseline: 229 "can't
                // reach" + 36 "already under attack" for 26 kills).
                let refusals: Vec<FoeRefusal> =
                    bot.world.messages.get(seen_msgs..).unwrap_or(&[]).iter().filter_map(|line| foe_refusal(line)).collect();
                let (foe_x, foe_z) =
                    bot.world.npcs.get(&slot).map(|npc| (npc.x, npc.z)).unwrap_or((bot.world.x, bot.world.z));
                // Weapon refusal (empty quiver, wrong ammo): the click is
                // refused every time, so fix the kit instead of clicking
                // (will_field live: melee run, shortbow, minutes of "no
                // ammo"). Melee re-plans its weapon, ranged reloads,
                // banks or blocks typed.
                let weapon_refused = bot.world.messages.get(seen_msgs..).unwrap_or(&[]).iter().find_map(|line| weapon_refusal(line));
                if let Some(refusal) = weapon_refused {
                    seen_msgs = bot.world.messages.len();
                    target_npc = None;
                    attempts = 0;
                    progress_at = bot.world.ticks;
                    match resolve_weapon_refusal(bot, refusal, no_bank)? {
                        AmmoFix::Resume => continue,
                        AmmoFix::BankTrip => return Ok((kills, true, false)),
                    }
                }
                // Proactive twin of the Taken refusal: the foe started
                // fighting someone else while we walked up (it faces
                // another player, or took a hit that was not ours: our
                // own first hit moves our xp, so xp flowing never counts).
                if !fighting && combat_xp(bot) == acquire_xp && bot.npc_engaged_by_other(slot) {
                    bot.warn(&format!("npc {slot} at ({foe_x},{foe_z}) engaged by another player, skipping"));
                    unreachable.ban_for((foe_x, foe_z), bot.world.ticks, BLOCKED_BAN_TICKS);
                    target_npc = None;
                    attempts = 0;
                    progress_at = bot.world.ticks;
                    continue;
                }
                if !refusals.is_empty() {
                    unreachable.ban_for((foe_x, foe_z), bot.world.ticks, BLOCKED_BAN_TICKS);
                    // The step toward a door-blocked foe re-burns the door
                    // (click + watch, refused again): inspect it, and when
                    // the server proves the door uncrossable the tile stays
                    // out for the whole fight instead of 200 ticks. A taken
                    // foe gets no step: skipped on the spot.
                    let step = if refusals.contains(&FoeRefusal::Unreachable) {
                        bot.approach_npc(slot, 60)
                    } else {
                        bot.warn(&format!("npc {slot} at ({foe_x},{foe_z}) taken, skipping"));
                        Ok(())
                    };
                    if let Err(step_error) = step {
                        if matches!(step_error, lifescape_sdk::Error::DoorDidNotOpen(_)) {
                            bot.warn(&format!("npc {slot} at ({foe_x},{foe_z}) behind uncrossable door, excluding"));
                            unreachable.ban_until((foe_x, foe_z), DOOR_BAN_TICKS);
                        }
                    }
                    seen_msgs = bot.world.messages.len();
                    target_npc = None;
                    attempts = 0;
                    progress_at = bot.world.ticks;
                    continue;
                }
                // Door-aware step: orthogonal adjacency via the router, which
                // opens shut doors on the way (goblin in a house, or bot
                // locked inside: the walk crosses the door instead of
                // spamming clicks). 3 failed bouts blacklist the foe.
                match bot.approach_npc(slot, 100) {
                    Ok(()) => {}
                    Err(error)
                        if matches!(
                            error,
                            lifescape_sdk::Error::Interrupted(_)
                                | lifescape_sdk::Error::Io(_)
                                | lifescape_sdk::Error::Login(_)
                        ) =>
                    {
                        return Err(error.into())
                    }
                    Err(error) => {
                        // Door proved uncrossable: no 3-bout retry (each bout
                        // is a click + watch the server refuses). Exclude the
                        // tile for the fight and repick at once.
                        if matches!(error, lifescape_sdk::Error::DoorDidNotOpen(_)) {
                            bot.warn(&format!("npc {slot} at ({foe_x},{foe_z}) behind uncrossable door, excluding: {error}"));
                            unreachable.ban_until((foe_x, foe_z), DOOR_BAN_TICKS);
                            target_npc = None;
                            attempts = 0;
                            progress_at = bot.world.ticks;
                            continue;
                        }
                        attempts += 1;
                        bot.warn(&format!("npc {slot} approach {attempts}/3 failed: {error}"));
                        if attempts >= 3 {
                            bot.warn(&format!(
                                "blacklist npc {slot} at ({foe_x},{foe_z}): 3 failed approaches from {}",
                                lifescape_sdk::logline::pos_lxz(bot.position())
                            ));
                            unreachable.ban_for((foe_x, foe_z), bot.world.ticks, BLOCKED_BAN_TICKS);
                            target_npc = None;
                            attempts = 0;
                            progress_at = bot.world.ticks;
                        }
                        continue;
                    }
                }
                // No xp and no steps for a whole stall window while the foe
                // lives: not fighting (locked in/out around a door the
                // router could not cross). Ban, step out toward the foe,
                // repick. Attempts reset on xp only: circling a blocked
                // house is movement, not progress, or 3 failed bouts would
                // never blacklist.
                if combat_xp(bot) != progress_xp {
                    progress_xp = combat_xp(bot);
                    progress_pos = (bot.world.x, bot.world.z);
                    progress_at = bot.world.ticks;
                    attempts = 0;
                } else if (bot.world.x, bot.world.z) != progress_pos {
                    progress_pos = (bot.world.x, bot.world.z);
                    progress_at = bot.world.ticks;
                } else if bot.world.ticks.saturating_sub(progress_at) >= FIGHT_STALL_TICKS {
                    bot.warn(&format!("stall on npc {slot}, repicking"));
                    unreachable.ban_for((foe_x, foe_z), bot.world.ticks, BLOCKED_BAN_TICKS);
                    let _ = bot.approach_npc(slot, 60);
                    target_npc = None;
                    attempts = 0;
                    progress_at = bot.world.ticks;
                    continue;
                }
                // One click opens the fight; re-click only while no evidence
                // proves it started (a swallowed click recovers in <= 5
                // ticks). No positive "you're fighting" message exists
                // server-side (all combat lines are refusals), so evidence
                // is xp flowing, hp taken, or the target animating — its
                // attack anim streams, ours never does. A held melee or
                // ranged fight is nudged only once it went quiet (no xp, no
                // step for 25 ticks: `strike::reattack_due`), never while
                // the server's swing loop runs. FIGHT_STALL/KILL_CAP stay
                // the backstops.
                if !fighting && bot.world.ticks.saturating_sub(last_attack) >= 5 {
                    if fight_engaged(
                        combat_xp(bot),
                        acquire_xp,
                        hitpoints(bot),
                        prev_hp,
                        bot.world.npcs.get(&slot).and_then(|npc| npc.anim),
                        acquire_anim,
                    ) {
                        fighting = true;
                        bot.log(&format!("engaged npc {slot}, holding clicks"));
                    } else if bot.adjacent_to_npc(slot) {
                        // Adjacent throws only: clicks from further out are
                        // silently converted to walks and prove nothing, so
                        // they must not burn the cold-click budget (the
                        // approach above is still closing).
                        // A fresh foe first takes the debuff (user 2026-11-25),
                        // whatever its answer the attack follows.
                        if cursed_foe != Some(slot) {
                            cursed_foe = Some(slot);
                            let cast = crate::kit::foe_curse::curse_foe(bot, slot)?;
                            if cast == crate::kit::foe_curse::CastResult::Skipped && !rune_gap_logged && crate::kit::foe_curse::lacks_runes(bot) {
                                rune_gap_logged = true;
                                bot.warn("no debuff runes in the pack, fighting without curses");
                            }
                        }
                        if !attack_npc(bot, slot, no_bank)? {
                            return Ok((kills, true, false));
                        }
                        last_attack = bot.world.ticks;
                        cold_clicks += 1;
                        if cold_clicks_spent(cold_clicks) {
                            let (foe_x, foe_z) = bot.world.npcs.get(&slot).map(|npc| (npc.x, npc.z)).unwrap_or((bot.world.x, bot.world.z));
                            bot.warn(&format!("{cold_clicks} silent clicks on npc {slot}, repicking"));
                            unreachable.ban_for((foe_x, foe_z), bot.world.ticks, BLOCKED_BAN_TICKS);
                            let _ = bot.approach_npc(slot, 60);
                            target_npc = None;
                            attempts = 0;
                            progress_at = bot.world.ticks;
                        }
                    }
                } else if fighting
                    && reattack_due(
                        bot.combat_style == "magic",
                        reattack_ticks(bot),
                        bot.world.ticks.saturating_sub(last_attack),
                        bot.world.ticks.saturating_sub(progress_at),
                    )
                {
                    if !attack_npc(bot, slot, no_bank)? {
                        return Ok((kills, true, false));
                    }
                    last_attack = bot.world.ticks;
                }
                prev_hp = hitpoints(bot);
                continue;
            }
            kills += 1;
            let loot_from = bot.world.ticks;
            // Out of combat: a ranged run picks its arrows back up first
            // and merges them into the quiver (its reserved slot is free
            // again), then the kill's bones are picked up and buried on
            // the spot (every style, user rule), then the regular loot.
            let mut taken = 0;
            if bot.combat_style == "ranged" {
                taken += crate::kit::loot::recover_arrows(bot)?;
                crate::kit::loot::merge_arrows(bot)?;
            }
            let buried = crate::kit::loot::bury_kill_bones(bot, foe_tile)?;
            taken += crate::kit::loot::loot_ground(bot)?;
            bot.log(&format!(
                "kill {kills} at {} (+{}t loot, bones {})",
                lifescape_sdk::logline::pos_lxz(bot.position()),
                bot.world.ticks.saturating_sub(loot_from),
                if buried { "buried" } else { "none" }
            ));
            // Loot can change the best: one re-evaluation when something
            // was picked up, never on empty kills.
            if taken > 0 {
                rewear(bot, "loot")?;
            }
            seen_msgs = bot.world.messages.len();
            progress_at = bot.world.ticks;
            attempts = 0;
            target_npc = None;
            // Trust the server, not the last string sent: a dropped press
            // shows up here as live != assumed and self-corrects instead
            // of locking rotation forever.
            let live = current_skill(bot, &style).to_string();
            if live != style {
                bot.log(&format!(
                    "style sync live={live} assumed={style} (atk={} str={} def={})",
                    melee_stat(bot, "attack"),
                    melee_stat(bot, "strength"),
                    melee_stat(bot, "defence"),
                ));
                style = live;
            }
            if let Some(want) = next_style(bot, &style) {
                if set_style(bot, want)? {
                    style = want.to_string();
                    bot.log(&format!(
                        "style -> {style} (atk={} str={} def={})",
                        melee_stat(bot, "attack"),
                        melee_stat(bot, "strength"),
                        melee_stat(bot, "defence")
                    ));
                }
            }
            if free_slots(bot) <= 1 || (!no_bank && food_count(bot) == 0 && (food_required || bank_stocks_food(bot))) {
                return Ok((kills, true, false));
            }
            continue;
        }
        unreachable.retain(bot.world.ticks);
        target_npc = attack_nearest(bot, spot, &mut unreachable)?;
        if let Some(slot) = target_npc {
            // Fresh engagement baseline per target: the click in
            // attack_nearest just went out, evidence starts now.
            fighting = false;
            acquire_xp = combat_xp(bot);
            prev_hp = hitpoints(bot);
            acquire_anim = bot.world.npcs.get(&slot).and_then(|npc| npc.anim);
            if let Some(foe) = bot.world.npcs.get(&slot) {
                foe_tile = (foe.x, foe.z);
            }
            last_attack = bot.world.ticks;
            engaged_at = bot.world.ticks;
            attempts = 0;
            cold_clicks = 0;
            // Magic opens with its cast (`attack_nearest` clicks no
            // Attack): runes short, the bank trip or the block comes
            // before the foe is touched.
            if bot.combat_style == "magic" && !attack_npc(bot, slot, no_bank)? {
                return Ok((kills, true, false));
            }
        } else if (bot.world.x - target.0).abs() + (bot.world.z - target.1).abs() > 8 {
            // Dead socket, not an empty field: typed instead of pacing.
            if let Err(error) = bot.approach(target.0, target.1, bot.world.level, 1, 1500) {
                if matches!(
                    error,
                    lifescape_sdk::Error::Interrupted(_) | lifescape_sdk::Error::Io(_) | lifescape_sdk::Error::Login(_)
                ) {
                    return Err(error.into());
                }
            }
            wait_ticks(bot, 5)?;
        } else {
            wait_ticks(bot, 5)?;
        }
    }
    Ok((kills, false, false))
}
/// Auto spot: broke beginners (no food carried, none banked) cannot
/// trade hits, so chickens until the account can afford to bleed.
/// Stocked accounts keep best_spot() exactly (t02 live: foodless at
/// melee 2 died to cow chip damage every few kills).
pub fn auto_spot(bot: &Bot) -> knowledge::combat_spots::CombatSpot {
    let level = melee_level(bot);
    if level <= 2 && food_count(bot) == 0 && !bank_stocks_food(bot) {
        if let Some(chickens) = knowledge::combat_spots::by_key("chickens") {
            return chickens;
        }
    }
    knowledge::combat_spots::best_spot(level)
}


/// Fallback after a death at `killer`: nearest surface spot that fits the
/// current melee level and is no harder than the killer (existing
/// `min_level` data only, no new threshold), killers excluded. Gear is
/// unchanged since the death (re-wear from survivors only), so an
/// easier-or-equal level range stays within gear reach. Nearest cluster to
/// the respawn position wins so the walk back stays short. None when
/// nothing reasonable is on foot: the caller banks instead.
pub fn fallback_spot(
    bot: &Bot,
    killer: &knowledge::combat_spots::CombatSpot,
    excluded: &[&str],
) -> Option<knowledge::combat_spots::CombatSpot> {
    let level = melee_level(bot);
    let here = (bot.world.x, bot.world.z);
    knowledge::combat_spots::all_spots()
        .into_iter()
        .filter(|spot| spot.entrance.is_none())
        .filter(|spot| !excluded.iter().any(|key| *key == spot.key))
        .filter(|spot| spot.min_level <= level && spot.min_level <= killer.min_level)
        .filter_map(|spot| {
            crate::kit::spots::ranked_clusters(bot, &spot)
                .into_iter()
                .map(|(spot_x, spot_z, _)| (spot_x - here.0).abs() + (spot_z - here.1).abs())
                .min()
                .map(|dist| (dist, spot))
        })
        .min_by_key(|(dist, _)| *dist)
        .map(|(_, spot)| spot)
}

#[cfg(test)]
mod tests {
    use super::{auto_spot, fallback_spot};
    use crate::kit::hunt::remaining_kills;
    use crate::kit::survival::{danger_error, DeathTally};
    use crate::tables_live::attach_live_tables;
    use lifescape_gamedata as knowledge;
    use lifescape_sdk::Bot;

    fn stat_bot(attack: u8, defence: u8, strength: u8) -> Bot {
        let mut bot = Bot::new("127.0.0.1", 43594, ".", ".");
        attach_live_tables(&mut bot);
        bot.world.stats.insert(0, (attack, 0));
        bot.world.stats.insert(1, (defence, 0));
        bot.world.stats.insert(2, (strength, 0));
        bot
    }



    /// Unlimited (0) stays unlimited past the first cluster; a bound
    /// never goes negative.
    #[test]
    fn remaining_kills_never_underflows() {
        assert_eq!(remaining_kills(0, 0), 0);
        assert_eq!(remaining_kills(0, 5), 0, "unlimited hunt survives kills");
        assert_eq!(remaining_kills(10, 3), 7);
        assert_eq!(remaining_kills(10, 10), 0);
    }

    /// The run budget is cumulative, not per cluster: each fight call
    /// receives only what the run has not spent yet.
    #[test]
    fn budget_left_shrinks_with_spent_ticks() {
        assert_eq!(super::budget_left(0, 100, 99999), 0, "unlimited stays unlimited");
        assert_eq!(super::budget_left(6000, 100, 100), 6000, "nothing spent yet");
        assert_eq!(super::budget_left(6000, 100, 3100), 3000, "half the run left");
        assert_eq!(super::budget_left(6000, 100, 6100), 0, "spent budget saturates, never wraps");
        assert_eq!(super::budget_left(6000, 5000, 100), 6000, "clock skew never grants extra");
    }


    /// Broke beginners hunt chickens, stocked ones keep best_spot.
    #[test]
    fn auto_spot_shelters_the_foodless() {
        let broke = stat_bot(2, 2, 2);
        assert_eq!(auto_spot(&broke).key, "chickens");
        let mut stocked = stat_bot(2, 2, 2);
        let bank_com = (stocked.tables.com_id)("bank_main:inv").expect("bank com in dumps");
        stocked.world.inv.insert(bank_com, [(0u8, (315u16, 3u32))].into_iter().collect());
        assert_eq!(auto_spot(&stocked).key, "cows");
    }







    /// Cluster flank filter: mixed flanks keep the bot's side only; an
    /// all-across list falls back to everything only when paid, and
    /// stays empty when unpaid so the caller fails named (t02 live:
    /// unpaid al_kharid_warriors from the west burned NoRoute dossiers
    /// and ended "ok killed 0").
    #[test]
    fn clusters_stay_on_the_hunting_flank() {
        let mixed = vec![(3252, 3243, 16), (3274, 3213, 4)];
        assert_eq!(crate::kit::hunt::same_flank_clusters((3260, 3240), &mixed, false), vec![(3252, 3243, 16)], "east cluster dropped");
        assert_eq!(crate::kit::hunt::same_flank_clusters((3270, 3220), &mixed, true), vec![(3274, 3213, 4)], "west cluster dropped");
        let east_only = vec![(3274, 3213, 4)];
        assert_eq!(crate::kit::hunt::same_flank_clusters((3270, 3220), &east_only, true), east_only, "paid all-across still hunts");
        assert!(crate::kit::hunt::same_flank_clusters((3260, 3240), &east_only, false).is_empty(), "unpaid all-across stays empty");
    }

    /// Auto re-pick from the west never idles on an across-toll pick: the
    /// fallback is a surface spot at or below the killer tier with a
    /// same-flank cluster to hunt (t02 live: auto warriors from Lumbridge
    /// ended the run with Usage instead of hunting).
    #[test]
    fn auto_toll_fallback_hunts_the_home_flank() {
        let mut bot = stat_bot(17, 17, 17);
        bot.world.x = 3219;
        bot.world.z = 3219;
        bot.world.level = 0;
        let killer = knowledge::combat_spots::by_key("al_kharid_warriors").expect("warriors");
        let excluded = vec![killer.key];
        let fallback = fallback_spot(&bot, &killer, &excluded).expect("a walkable repli exists");
        assert_ne!(fallback.key, killer.key, "never re-pick the across spot");
        assert!(fallback.entrance.is_none(), "surface only, the router never rides down");
        assert!(fallback.min_level <= killer.min_level, "no harder than the across pick, got: {}", fallback.key);
        let targets = crate::kit::spots::ranked_clusters(&bot, &fallback);
        assert!(!targets.is_empty(), "fallback has same-level spawns");
        let kept = crate::kit::hunt::same_flank_clusters((bot.world.x, bot.world.z), &targets, false);
        assert!(!kept.is_empty(), "{} has no west-flank cluster to hunt", fallback.key);
    }





    /// One death excludes the killer from every later re-pick: the
    /// fallback is never the spot that just killed (t02 live: warriors
    /// -> Lumbridge -> warriors on foot, forever).
    #[test]
    fn death_excludes_the_killer_spot() {
        let bot = stat_bot(9, 9, 9);
        let killer = knowledge::combat_spots::by_key("cows").expect("cows");
        let mut tally = DeathTally::fresh();
        tally.note_death(killer.key, 0);
        assert!(tally.excludes("cows"));
        let fallback =
            fallback_spot(&bot, &killer, tally.excluded()).expect("a same-tier repli exists");
        assert_ne!(fallback.key, "cows", "never re-pick the killer identically");
        assert!(fallback.entrance.is_none(), "surface only, the router never rides down");
        assert!(
            fallback.min_level <= killer.min_level,
            "no harder than what just killed, got: {}",
            fallback.key
        );
    }

    /// Nothing safer on foot (every surface spot excluded or above the
    /// melee level): no fallback, the caller banks instead of re-picking.
    #[test]
    fn no_fallback_when_nothing_reasonable() {
        let bot = stat_bot(2, 2, 2);
        let killer = knowledge::combat_spots::by_key("chickens").expect("chickens");
        let all: Vec<&str> =
            knowledge::combat_spots::all_spots().iter().map(|spot| spot.key).collect();
        assert!(
            fallback_spot(&bot, &killer, &all).is_none(),
            "everything excluded: bank, never re-pick"
        );
    }

    /// Two deaths in a row (no kill, no bank trip between) fail typed
    /// Unreachable instead of walking back a third time.
    #[test]
    fn two_deaths_fail_typed_unreachable() {
        let mut tally = DeathTally::fresh();
        tally.note_death("al_kharid_warriors", 0);
        assert!(!tally.fatal(), "one death re-picks, never fails");
        tally.note_death("cows", 0);
        assert!(tally.fatal(), "two consecutive deaths are fatal");
        let error = danger_error("cows", tally.deaths());
        assert!(
            matches!(&error, crate::ScriptError::Sdk(lifescape_sdk::Error::Unreachable(_))),
            "typed Unreachable, got: {error}"
        );
        assert!(error.to_string().contains("too dangerous after 2 deaths"), "explicit, got: {error}");
        assert!(error.to_string().contains("re-gear"), "points at the fix, got: {error}");
    }

    /// A kill or a bank trip between deaths starts a new streak (deaths
    /// with progress between are not consecutive); the killer stays out
    /// for the run.
    #[test]
    fn progress_resets_the_death_streak() {
        let mut tally = DeathTally::fresh();
        tally.note_death("cows", 0);
        tally.note_progress();
        assert_eq!(tally.deaths(), 0, "kill/bank resets the streak");
        assert!(!tally.fatal());
        assert!(tally.excludes("cows"), "the killer stays out for the run");
        tally.note_death("goblins", 0);
        assert!(!tally.fatal(), "progress between deaths: new streak, not fatal");
    }
}

#[cfg(test)]
mod engaged_tests {
    use super::fight_engaged;


    /// Engagement evidence: each channel alone proves the fight (xp
    /// only flows on our hits, hp only drops on damage taken, target
    /// anim only changes when it acts); all quiet means the click
    /// never landed.
    #[test]
    fn fight_engaged_reads_any_channel() {
        assert!(!fight_engaged(100, 100, 18, 18, None, None), "silence is not engagement");
        assert!(fight_engaged(120, 100, 18, 18, None, None), "xp flow is engagement");
        assert!(fight_engaged(100, 100, 15, 18, None, None), "damage taken is engagement");
        assert!(fight_engaged(100, 100, 18, 18, Some(7), None), "target animating is engagement");
        assert!(!fight_engaged(100, 100, 19, 18, None, None), "regen/heal is not engagement");
    }

    /// Cold-click budget: 39 silent clicks hold, the 40th repicks.
    #[test]
    fn cold_click_budget_spent_at_forty() {
        assert!(!super::cold_clicks_spent(0), "fresh target holds");
        assert!(!super::cold_clicks_spent(39), "39 silent clicks hold");
        assert!(super::cold_clicks_spent(40), "40 silent clicks repick");
    }
}

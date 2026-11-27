//! Runecraft air..body (T): essence + talisman through the mysterious
//! ruins to the altar inside, exit portal out, banked loads through
//! `kit::cycle`. Essence comes from the mine via Aubury (P3.1, after Rune
//! Mysteries); this script spends banked essence + talisman and returns
//! runes for spells and sale (catalogue §5.8, P1 air + earth).
//! No tiaras in 274: altar entry is talisman-only (server `runecraft.rs2`).
//!
//! Process: poste ruines puis autel (`ruin`, `altar_rc`) · action lier
//! l'essence · interface directe (op1, pas de dialogue) · intrants essence
//! + talisman (non consommé) · produits runes (multiplicateur de niveau).

#![forbid(unsafe_code)]

use lifescape_gamedata as knowledge;
use lifescape_sdk::Bot;
use super::runecraft_temple::{craft_at_altar, exit_temple, in_temple};
use crate::kit::bank::{bank_trip, bank_withdraw_items, nearest_bank};
use crate::kit::cycle::{resolve_keep, run, StepControl};
use crate::kit::pack::{free_slots, obj_id, pack_total};
use crate::kit::survival::{check_events, is_death_abort, learn_level, wait_pack_streamed};
use crate::quests::common::use_item_on_loc;
use crate::{ScriptError, ScriptResult};

pub const RUNECRAFT_STAT: u8 = 20;
pub const ESSENCE: &str = "blankrune";
/// (prefix, level, talisman, rune): six F2P altars, catalogue §5.8.
pub const RUNES: [(&str, i64, &str, &str); 6] = [
    ("air", 1, "air_talisman", "airrune"),
    ("mind", 2, "mind_talisman", "mindrune"),
    ("water", 5, "water_talisman", "waterrune"),
    ("earth", 9, "earth_talisman", "earthrune"),
    ("fire", 14, "fire_talisman", "firerune"),
    ("body", 20, "body_talisman", "bodyrune"),
];

/// Row for a rune, talisman or prefix name (`None` for members or junk).
pub fn rune_for(name: &str) -> Option<(&'static str, i64, &'static str, &'static str)> {
    RUNES.iter().find(|(prefix, _, talisman, rune)| prefix.eq_ignore_ascii_case(name) || talisman.eq_ignore_ascii_case(name) || rune.eq_ignore_ascii_case(name)).copied()
}

/// Overworld ruin tile of one prefix from the D57 stations (D63 F2P).
pub fn ruin_tile(prefix: &str) -> Option<(i64, i64, i64)> {
    let want = format!("{prefix}temple_ruined");
    knowledge::stations::stations_of("ruin").into_iter().find(|entry| entry.loc == want).map(|entry| (entry.x, entry.z, entry.level))
}

/// Top the pack up with the banked talisman (kept, never consumed) then
/// essence, at most `cap` (the essence the `--want` runes still need:
/// one altar click binds all of it), nothing when the booth is far (the
/// caller reports `blocked`).
fn fill_essence(bot: &mut Bot, bank: &lifescape_gamedata::banks::Bank, essence: u16, talisman: u16, cap: u32) -> Result<(), ScriptError> {
    if !crate::kit::withdraw::reach_bank_for(bot, bank, &[essence, talisman])? {
        return Ok(());
    }
    if pack_total(bot, talisman) == 0 {
        bank_withdraw_items(bot, bank, &[talisman], 1)?;
    }
    let free = free_slots(bot) as u32;
    let take = free.saturating_sub(1).min(cap.saturating_sub(pack_total(bot, essence)));
    if take > 0 {
        bank_withdraw_items(bot, bank, &[essence], take)?;
    }
    Ok(())
}

/// One full load: walk to the ruins, talisman in, craft at the altar,
/// portal out. Returns the essence the altar consumed. A sterile altar
/// never strands: the error reports the last game message and the portal
/// is still attempted before failing.
fn craft_load(
    bot: &mut Bot,
    essence: u16,
    talisman_name: &str,
    ruin: &str,
    altar: &str,
    portal: &str,
    prefix: &str,
    ruin_at: (i64, i64, i64),
) -> Result<u32, ScriptError> {
    bot.travel_to(lifescape_sdk::plan::Tile { x: ruin_at.0 as i32, z: ruin_at.1 as i32, level: ruin_at.2 as i32 })?;
    // A market pause on the way banked the pack but the tools (live
    // 2026-11-21 kai_ellis: the essence deposited, the trip replanned to
    // the ruins): `Failed`, the cycle takes the load again.
    if pack_total(bot, essence) == 0 {
        return Err(crate::fail(bot, format!("{ESSENCE} left the pack on the way to {ruin}")));
    }
    use_item_on_loc(bot, talisman_name, &[ruin])?;
    let made = match craft_at_altar(bot, essence, ESSENCE, altar) {
        Ok(made) => made,
        Err(error) => {
            // A pause can leave the bot at the Varrock square: the
            // portal is only worked from inside the temple.
            if in_temple(prefix, bot.position()) {
                let _ = exit_temple(bot, prefix, portal);
            }
            return Err(error);
        }
    };
    exit_temple(bot, prefix, portal)?;
    Ok(made)
}

/// Craft banked loads in the open session: `runecraft [rune|talisman] [count]`
/// (air when omitted, 0 = forever). Missing essence or talisman blocks
/// with its name: the brain files the obtain task.
pub fn run_runecraft(bot: &mut Bot, args: &[String]) -> ScriptResult {
    let (resource, rest) = crate::kit::cycle::split_resource(args);
    let spec = crate::kit::cycle::parse_cli("runecraft", &rest)?;
    if spec.allow_paid {
        bot.allow_paid = true;
        bot.log("toll gates allowed for this run");
    }
    bot.allow_shop = spec.allow_shop;
    let task_keep = resolve_keep(bot, &spec)?;
    wait_pack_streamed(bot)?;
    check_events(bot)?;
    let wanted = resource.as_deref().unwrap_or("air");
    let (prefix, need, talisman_name, rune_name) = rune_for(wanted).ok_or_else(|| ScriptError::Usage(format!("no F2P runecraft rune named {wanted:?} at {}", lifescape_sdk::logline::pos_lxz(bot.position()))))?;
    let level = learn_level(bot, RUNECRAFT_STAT, 1);
    if level < need {
        return Err(crate::kit::cycle::blocked_level("runecraft", i64::from(need)));
    }
    let essence = obj_id(bot, ESSENCE)?;
    let talisman = obj_id(bot, talisman_name)?;
    let _ = obj_id(bot, rune_name)?;
    let ruin = format!("{prefix}temple_ruined");
    let altar = format!("{prefix}_altar");
    let portal = format!("{prefix}temple_exit_portal");
    let ruin_at = ruin_tile(prefix).ok_or_else(|| ScriptError::Usage(format!("no {ruin} post in the dump at {}", lifescape_sdk::logline::pos_lxz(bot.position()))))?;
    let mut bank = nearest_bank(bot)?;
    bot.log(&format!("bank at ({},{})", bank.x, bank.z));
    let mut keep_stock: Vec<u16> = vec![essence, talisman];
    keep_stock.extend(task_keep.iter().copied());
    bank_trip(bot, &bank, &keep_stock, 0)?;
    // Runes per essence at this level: the `--want` runes still due set
    // the essence carried (nothing gained yet before the run).
    let per_essence = lifescape_gamedata::action_odds::runes_per_essence(rune_name, level).unwrap_or(1).max(1) as u32;
    fill_essence(bot, &bank, essence, talisman, crate::kit::want::inputs_for(spec.targets.want_count.unwrap_or(u32::MAX), per_essence))?;
    if pack_total(bot, essence) == 0 {
        return Err(ScriptError::Blocked { missing: vec![ESSENCE.to_string()] });
    }
    if pack_total(bot, talisman) == 0 {
        return Err(ScriptError::Blocked { missing: vec![talisman_name.to_string()] });
    }
    let outcome = run(bot, &spec, |step_bot, state| {
        check_events(step_bot)?;
        if pack_total(step_bot, essence) == 0 || pack_total(step_bot, talisman) == 0 {
            // After a market pause the bot stands at the Varrock square:
            // restock at the bank nearest to where it is now.
            bank = nearest_bank(step_bot)?;
            bank_trip(step_bot, &bank, &keep_stock, 0)?;
            let per = lifescape_gamedata::action_odds::runes_per_essence(rune_name, learn_level(step_bot, RUNECRAFT_STAT, level)).unwrap_or(1).max(1) as u32;
            fill_essence(step_bot, &bank, essence, talisman, crate::kit::want::inputs_for(state.want_left(step_bot, &spec), per))?;
            if pack_total(step_bot, essence) == 0 {
                return Err(ScriptError::Blocked { missing: vec![ESSENCE.to_string()] });
            }
            if pack_total(step_bot, talisman) == 0 {
                return Err(ScriptError::Blocked { missing: vec![talisman_name.to_string()] });
            }
        }
        let made = match craft_load(step_bot, essence, talisman_name, &ruin, &altar, &portal, prefix, ruin_at) {
            Err(error) if is_death_abort(&error) => {
                step_bot.warn("died runecrafting, restocking to retry");
                return Ok(StepControl::Continue);
            }
            Err(error) => return Err(error),
            Ok(made) => made,
        };
        bank = nearest_bank(step_bot)?;
        bank_trip(step_bot, &bank, &keep_stock, 0)?;
        Ok(state.load_done(step_bot, &format!("bound {made} {rune_name} ({prefix}={level})")))
    });
    outcome
}

#[cfg(test)]
mod tests {
    use super::{rune_for, ruin_tile, ESSENCE, RUNECRAFT_STAT, RUNES};
    use super::super::runecraft_temple::PORTALS;
    use crate::kit::pack::obj_id;
    use crate::tables_live::attach_live_tables;
    use lifescape_gamedata as knowledge;
    use lifescape_sdk::Bot;

    fn offline_bot() -> Bot {
        let mut bot = Bot::new("127.0.0.1", 43594, ".", ".");
        attach_live_tables(&mut bot);
        bot
    }

    /// Six F2P rows match the extra runecraft recipes: level, essence in,
    /// rune out, ruin post (server `runecraft.dbrow` 50-75 tenths).
    #[test]
    fn table_matches_extra_recipes() {
        assert_eq!(RUNES.len(), 6);
        let extras = knowledge::extra_recipes::by_kind("runecraft");
        assert_eq!(extras.len(), 6);
        for (prefix, level, talisman, rune) in RUNES {
            let row = extras.iter().find(|entry| entry.source == format!("craft_{prefix}")).expect("craft row");
            assert_eq!(row.level, level, "{prefix} level");
            assert_eq!(row.station.as_deref(), Some("ruin"), "{prefix} post");
            assert!(row.inputs.iter().any(|(name, count)| name == ESSENCE && *count == 1), "{prefix} eats essence");
            assert!(row.inputs.iter().any(|(name, count)| name == talisman && *count == 1), "{prefix} needs its talisman");
            assert!(row.outputs.iter().any(|(name, count)| name == rune && *count == 1), "{prefix} pays its rune");
            assert_eq!(rune_for(rune), Some((prefix, level, talisman, rune)), "{rune} resolves");
            assert_eq!(rune_for(talisman), Some((prefix, level, talisman, rune)), "{talisman} resolves");
        }
        assert_eq!(rune_for("AIR"), Some(("air", 1, "air_talisman", "airrune")), "case-insensitive");
        assert!(rune_for("chaos_talisman").is_none(), "members never resolves");
        assert!(rune_for("lawrune").is_none(), "members never resolves");
        assert!(rune_for("coins").is_none(), "junk never resolves");
    }

    /// Essence, talismans and runes resolve through live tables, all F2P.
    #[test]
    fn ids_resolve_and_f2p() {
        let bot = offline_bot();
        obj_id(&bot, ESSENCE).expect("essence in tables");
        for (_, _, talisman, rune) in RUNES {
            obj_id(&bot, talisman).expect("talisman in tables");
            obj_id(&bot, rune).expect("rune in tables");
            for name in [ESSENCE, talisman, rune] {
                let found = knowledge::objs_by_name(name).into_iter().next().unwrap_or_else(|| panic!("{name} in dumps"));
                assert_eq!(found.members, Some(false), "{name} F2P");
            }
        }
    }

    /// Six ruins and six altars stand placed; every prefix resolves a ruin
    /// tile, and ruins/altars/exit portals exist in the loc dump.
    #[test]
    fn ruins_and_altars_stand_placed() {
        assert_eq!(knowledge::stations::stations_of("ruin").len(), 6, "ruins");
        assert_eq!(knowledge::stations::stations_of("altar_rc").len(), 6, "altars");
        for (prefix, _, _, _) in RUNES {
            assert!(ruin_tile(prefix).is_some(), "{prefix} ruin tile");
            assert!(!knowledge::locs_by_name(&format!("{prefix}temple_ruined")).is_empty(), "{prefix} ruins in locs");
            assert!(!knowledge::locs_by_name(&format!("{prefix}_altar")).is_empty(), "{prefix} altar in locs");
            assert!(!knowledge::locs_by_name(&format!("{prefix}temple_exit_portal")).is_empty(), "{prefix} portal in locs");
        }
        assert!(ruin_tile("cosmic").is_none(), "members never placed");
    }

    /// Exit portal rows cover exactly the six F2P altars, with distinct
    /// temple tiles (server land files l44_75..l39_75; the air pair is
    /// live-proven: altar 2843,4833, portal 2841,4828, exit 2983,3288).
    #[test]
    fn portals_cover_f2p_altars() {
        assert_eq!(PORTALS.len(), RUNES.len(), "one portal per F2P altar");
        for (prefix, id, x, z) in PORTALS {
            let row = rune_for(prefix).unwrap_or_else(|| panic!("{prefix} portal without a rune row"));
            assert_eq!(row.0, prefix, "{prefix} prefix");
            assert!((2465..=2470).contains(&id), "{prefix} portal id {id}");
            assert!((2500..2900).contains(&x) && (4820..4860).contains(&z), "{prefix} portal tile ({x},{z})");
        }
        assert!(PORTALS.contains(&("air", 2465, 2841, 4828)), "live-proven air portal");
        let mut tiles: Vec<(i32, i32)> = PORTALS.iter().map(|(_, _, x, z)| (*x, *z)).collect();
        tiles.sort();
        tiles.dedup();
        assert_eq!(tiles.len(), PORTALS.len(), "distinct portal tiles");
    }

    /// Level gate reads the live runecraft level (stat 20, quest-unlocked
    /// skill: 0 refused for air, 8 refused for earth, 9 passes).
    #[test]
    fn level_gate_reads_live_runecraft() {
        assert_eq!(lifescape_sdk::provenance::skill_id("runecraft"), Some(RUNECRAFT_STAT), "stat 20");
        let mut bot = offline_bot();
        bot.world.stats.insert(RUNECRAFT_STAT, (8, 0));
        let level = crate::kit::survival::learn_level(&bot, RUNECRAFT_STAT, 1);
        assert!(level < rune_for("earth").expect("earth").1, "8 refused for earth");
        assert!(level >= rune_for("air").expect("air").1, "8 passes for air");
    }

    /// Catalogue §2: no tiaras exist in the 274 dumps (talisman-only entry).
    #[test]
    fn no_tiaras_in_274() {
        assert!(knowledge::all_objs().iter().all(|entry| !entry.name.unwrap_or_default().contains("tiara")), "tiaras absent");
    }
}

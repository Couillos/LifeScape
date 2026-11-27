//! Shared quest solver kit (dialogue, bank trips, give/take loops).
//! Every wait is a pump loop to an
//! observable state plus a tick bound, never wall-clock sleep.

use lifescape_gamedata::{self as gamedata, quest_requirements::QuestRequirements};
use lifescape_sdk::{Bot, Error};
use lifescape_sdk::waits::wait_ticks;

use crate::{ScriptError, ScriptResult};

/// Object id for a debugname, failing loudly on unknown names.
pub fn obj_id(name: &str) -> Result<u16, ScriptError> {
    gamedata::objs_by_name(name)
        .into_iter()
        .next()
        .map(|entry| entry.obj_id as u16)
        .ok_or_else(|| ScriptError::Sdk(Error::State(format!("unknown object {name:?}"))))
}

/// Varp id for a debugname, failing loudly on unknown names.
pub fn varp_id(name: &str) -> Result<u16, ScriptError> {
    gamedata::varps::id_by_name(name)
        .and_then(|id| u16::try_from(id).ok())
        .ok_or_else(|| ScriptError::Sdk(Error::State(format!("unknown varp {name:?}"))))
}

/// Live varp value, defaulting to 0 when the server never sent it.
pub fn varp(bot: &Bot, name: &str) -> i32 {
    varp_id(name).ok().and_then(|id| bot.world.varps.get(&id).copied()).unwrap_or(0)
}

/// True when any chat text or game message contains `needle`.
pub fn has_message(bot: &Bot, needle: &str) -> bool {
    let needle = needle.to_lowercase();
    bot.world.texts.values().any(|line| line.to_lowercase().contains(&needle))
        || bot.world.messages.iter().any(|line| line.to_lowercase().contains(&needle))
}

/// (backpack com, slot) holding `obj`, or a state error when absent.
pub fn inv_slot(bot: &Bot, obj: u16) -> Result<(u16, u8), ScriptError> {
    let (com, slots) = bot.backpack();
    let com = com.ok_or_else(|| ScriptError::Sdk(Error::State("backpack not streamed".to_string())))?;
    slots.into_iter().find(|(_, (held, _))| *held == obj).map(|(slot, _)| (com, slot)).ok_or_else(|| {
        ScriptError::Sdk(Error::State(format!("item {obj} is not in the backpack at {}", lifescape_sdk::logline::pos_lxz(bot.position()))))
    })
}

/// Count of `obj` carried in the backpack.
pub fn count(bot: &Bot, obj: u16) -> u32 {
    bot.inventory().get(&obj).copied().unwrap_or(0)
}

/// Count of `obj` worn (wornitems:wear container).
pub fn worn_count(bot: &Bot, obj: u16) -> u32 {
    let Some(worn_com) = gamedata::com_id("wornitems:wear") else { return 0 };
    bot.world.inv.get(&worn_com).map(|slots| slots.values().filter(|(held, _)| *held == obj).map(|(_, n)| *n).sum()).unwrap_or(0)
}

/// Nearest loc whose debugname contains one of `names`, on this level and
/// within `radius` tiles. Static locs come from one service batch around
/// the bot; the pump loop only waits for the live stream. A down service
/// fails loud with `nav-down`, never a local guess.
pub fn find_loc(bot: &mut Bot, names: &[&str], radius: i32) -> Result<(i32, i32, i32, u16), ScriptError> {
    let from = (bot.world.x, bot.world.z);
    find_loc_from(bot, names, radius, from)
}

/// Same as `find_loc` but measuring nearness from a reference tile instead
/// of the bot: the tutorial server points its hint arrow at the intended
/// tree/rock, which is not always the closest one (fences in between).
pub fn find_loc_from(bot: &mut Bot, names: &[&str], radius: i32, from: (i32, i32)) -> Result<(i32, i32, i32, u16), ScriptError> {
    let wants: Vec<String> = names.iter().map(|name| name.to_lowercase()).collect();
    let (here_x, here_z) = (bot.world.x, bot.world.z);
    let level = bot.world.level;
    // One static batch up front (static data never moves under the pump
    // loop); the loop below only waits for the live stream. A down
    // service fails loud here with `nav-down`, never a local guess.
    let static_rows = bot.static_locs_near(here_x, here_z, level, radius)?;
    let matches =
        |x: i32, z: i32, tile_level: i32, loc: u16, best: &mut Option<(i32, i32, i32, i32, u16)>| {
            if tile_level != level {
                return;
            }
            let dist = (x - from.0).abs() + (z - from.1).abs();
            if dist > radius {
                return;
            }
            let label =
                gamedata::loc_by_id(loc as usize).and_then(|entry| entry.name).unwrap_or_default().to_lowercase();
            if !wants.iter().any(|want| label.contains(want)) {
                return;
            }
            if best.is_none_or(|known| dist < known.0) {
                *best = Some((dist, x, z, tile_level, loc));
            }
        };
    let target = bot.world.ticks + 20;
    loop {
        let mut best: Option<(i32, i32, i32, i32, u16)> = None;
        // A live change at a tile replaces its static loc: a banana tree
        // picked to `bananatreefour` (or a depleted rock) answers only to
        // its live id; clicking the static `bananatreefull` id was
        // silently ignored (leo_king 2026-11-15, 2400 ticks of clicks).
        for row in &static_rows {
            if bot.world.locs.contains_key(&(row.x, row.z, row.level)) {
                continue;
            }
            matches(row.x, row.z, row.level, row.loc, &mut best);
        }
        for (tile, loc) in &bot.world.locs {
            let Some((loc_id, _, _)) = loc else { continue };
            matches(tile.0, tile.1, tile.2, *loc_id, &mut best);
        }
        // The served static map keeps one loc per tile: a wall on the
        // same tile hides a station (live admin 2026-11-15: the body
        // altar ruins at (3052,3444) read "no loc bodytemple_ruined" from
        // the next tile). The station dump names them all.
        if best.is_none() {
            for station in gamedata::stations::all_stations() {
                if let Ok(loc) = u16::try_from(station.loc_id) {
                    if !bot.world.locs.contains_key(&(station.x as i32, station.z as i32, station.level as i32)) {
                        matches(station.x as i32, station.z as i32, station.level as i32, loc, &mut best);
                    }
                }
            }
        }
        if let Some((_, x, z, level, loc)) = best {
            return Ok((x, z, level, loc));
        }
        if bot.world.ticks >= target {
            return Err(ScriptError::Sdk(Error::Unreachable(format!("no loc {names:?} near ({},{}) (radius {radius})", from.0, from.1))));
        }
        bot.pump(2)?;
    }
}

/// Walk to an NPC: an explicit spot when given, else its nearest F2P spawn.
pub fn go_to_npc(bot: &mut Bot, name: &str, near: Option<(i32, i32)>) -> Result<(), ScriptError> {
    if let Some((near_x, near_z)) = near {
        if (near_x - bot.world.x).abs() + (near_z - bot.world.z).abs() > 2 {
            bot.intend(&format!("walking to {name} near {near_x},{near_z}"));
            bot.approach(near_x, near_z, bot.world.level, 2, 15000)?;
        }
        bot.intend(&format!("talking to {name}"));
        return Ok(());
    }
    let mut spawns: Vec<(i32, i32, i32)> = gamedata::npcs_by_name(name)
        .into_iter()
        .filter(|entry| entry.members != Some(true))
        .flat_map(|entry| entry.spawns)
        .map(|spot| (spot.x as i32, spot.z as i32, spot.level as i32))
        .collect();
    if spawns.is_empty() {
        return Err(ScriptError::Sdk(Error::State(format!("unknown NPC {name:?} (check the debugname in gamedata)"))));
    }
    spawns.sort_by_key(|spot| (spot.0 - bot.world.x).abs() + (spot.1 - bot.world.z).abs());
    let (spot_x, spot_z, spot_level) = spawns[0];
    if spot_level != bot.world.level || (spot_x - bot.world.x).abs() + (spot_z - bot.world.z).abs() > 2 {
        bot.intend(&format!("walking to {name} at {spot_x},{spot_z},{spot_level}"));
        bot.approach(spot_x, spot_z, spot_level, 2, 15000)?;
    }
    bot.intend(&format!("talking to {name}"));
    Ok(())
}

/// Talk to an NPC from the best adjacent tile, with one relogin retry when
/// the NPC stream flickers. True when a dialogue opened.
pub fn talk(bot: &mut Bot, name: &str, near: Option<(i32, i32)>, timeout: u64) -> Result<bool, ScriptError> {
    if scan_and_talk(bot, name, near, timeout)? {
        return Ok(true);
    }
    bot.intend("relogging to resync NPCs");
    if bot.relogin().is_ok() {
        let _ = bot.close_modal();
        bot.pump(5)?;
        if scan_and_talk(bot, name, None, timeout)? {
            return Ok(true);
        }
    }
    Ok(false)
}

fn scan_and_talk(bot: &mut Bot, name: &str, near: Option<(i32, i32)>, timeout: u64) -> Result<bool, ScriptError> {
    if let Some((near_x, near_z)) = near {
        if (bot.world.x - near_x).abs() + (bot.world.z - near_z).abs() > 4 {
            // Dead socket, not a far NPC: typed instead of scanning blind.
            if let Err(error) = bot.walk_to(near_x, near_z, bot.world.level, 1250) {
                if matches!(
                    error,
                    lifescape_sdk::Error::Interrupted(_) | lifescape_sdk::Error::Io(_) | lifescape_sdk::Error::Login(_)
                ) {
                    return Err(error.into());
                }
            }
        }
    }
    let target = bot.world.ticks + timeout;
    let mut slot = None;
    while bot.world.ticks < target && slot.is_none() {
        bot.pump(5)?;
        slot = bot.find_npc(name);
    }
    let Some(slot) = slot else { return Ok(false) };
    // Click from where we stand first, then from adjacent tiles.
    let npc_pos = bot.world.npcs.get(&slot).map(|npc| (npc.x, npc.z));
    if click_npc(bot, slot)? {
        return Ok(true);
    }
    if let Some((npc_x, npc_z)) = npc_pos {
        let mut tiles: Vec<(i32, i32)> = (-1..=1).flat_map(|dx| (-1..=1).map(move |dz| (npc_x + dx, npc_z + dz))).filter(|tile| *tile != (npc_x, npc_z)).collect();
        tiles.sort_by_key(|tile| (tile.0 - bot.world.x).abs() + (tile.1 - bot.world.z).abs());
        for (tile_x, tile_z) in tiles {
            // Dead socket, not a bad angle: typed instead of trying sides.
            match bot.walk_to(tile_x, tile_z, bot.world.level, 750) {
                Err(error)
                    if matches!(
                        error,
                        lifescape_sdk::Error::Interrupted(_) | lifescape_sdk::Error::Io(_) | lifescape_sdk::Error::Login(_)
                    ) =>
                {
                    return Err(error.into())
                }
                Err(_) => continue,
                Ok(()) => {}
            }
            if click_npc(bot, slot)? {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// A dialogue (or main interface) already open before an NPC click is not
/// the NPC's answer: the server closes it on the click (`OpNpcHandler` ->
/// `clearPendingAction` -> `closeModal`) and opens the real dialogue only
/// once the player reaches the NPC. Counted as "opened", the talk ends on
/// the close and nobody continues the real one (nina_rhodes, frank_lane:
/// Terrova's rune dialogue left open, `FAIL runes held`). Overlays stay.
pub(crate) fn stale_modal_before_click(modal: Option<&lifescape_sdk::world::Modal>) -> bool {
    modal.is_some_and(|open| matches!(open.layer.as_str(), "chat" | "main" | "main_side"))
}

fn click_npc(bot: &mut Bot, slot: u16) -> Result<bool, ScriptError> {
    if stale_modal_before_click(bot.world.modal.as_ref()) {
        bot.close_modal()?;
        let target = bot.world.ticks + 10;
        while bot.world.modal.is_some() && bot.world.ticks < target {
            bot.pump(2)?;
        }
    }
    let seen = bot.world.messages.len();
    bot.talk_to(slot)?;
    let target = bot.world.ticks + 15;
    while bot.world.modal.is_none() && bot.world.ticks < target {
        bot.pump(5)?;
        if bot.world.messages[seen..].iter().any(|line| line.to_lowercase().contains("can't reach that")) {
            break;
        }
    }
    Ok(bot.world.modal.is_some())
}

/// Talk, answering with the first keyword-matching option (first option as
/// fallback so a choice page never stalls forever).
pub fn talk_like(bot: &mut Bot, name: &str, keywords: &[&str], near: Option<(i32, i32)>, timeout: u64) -> Result<(), ScriptError> {
    go_to_npc(bot, name, near)?;
    if bot.world.modal.is_some() {
        bot.close_modal()?;
        bot.pump(5)?;
    }
    if !talk(bot, name, near, timeout)? {
        return Err(ScriptError::Sdk(Error::Unreachable(format!("cannot talk to {name} at {}", lifescape_sdk::logline::pos_lxz(bot.position())))));
    }
    finish_dialog_like(bot, keywords, timeout)
}

/// Talk with fixed answers (Cook-style two-step).
pub fn talk_plain(bot: &mut Bot, name: &str, answers: &[&str], near: Option<(i32, i32)>, timeout: u64) -> Result<(), ScriptError> {
    go_to_npc(bot, name, near)?;
    if bot.world.modal.is_some() {
        bot.close_modal()?;
        bot.pump(5)?;
    }
    if !talk(bot, name, near, timeout)? {
        return Err(ScriptError::Sdk(Error::Unreachable(format!("cannot talk to {name} at {}", lifescape_sdk::logline::pos_lxz(bot.position())))));
    }
    finish_dialog_exact(bot, answers, timeout)?;
    Ok(())
}

/// True when the quest-complete scroll is on screen.
pub fn completion_open(bot: &Bot) -> bool {
    if bot.world.modal.as_ref().is_none_or(|modal| modal.layer != "main") {
        return false;
    }
    let text: String = bot.world.texts.values().cloned().collect::<Vec<_>>().join(" ").to_lowercase();
    text.contains("you have completed") || text.contains("quest points.")
}

/// Choose any option containing a keyword (else the first), continue pages,
/// close completion scrolls. True when the dialogue closed or completed.
pub fn finish_dialog_like(bot: &mut Bot, keywords: &[&str], timeout: u64) -> Result<(), ScriptError> {
    let target = bot.world.ticks + timeout;
    let mut answered: Vec<String> = Vec::new();
    let mut no_option_since: Option<u64> = None;
    let mut still_texts: Vec<String> = Vec::new();
    let mut still_rounds = 0u32;
    while bot.world.ticks < target {
        let frames = bot.pump(2)?;
        if completion_open(bot) {
            bot.close_modal()?;
            bot.pump(5)?;
            return Ok(());
        }
        let options = bot.chat_options();
        let fresh: Vec<(u16, String)> = options.into_iter().filter(|(_, text)| !answered.contains(text)).collect();
        if !fresh.is_empty() {
            no_option_since = None;
            still_rounds = 0;
            let mut choice: Option<(u16, String)> = None;
            for keyword in keywords {
                let needle = keyword.to_lowercase();
                if let Some(found) = fresh.iter().find(|(_, text)| text.to_lowercase().contains(&needle)) {
                    choice = Some(found.clone());
                    break;
                }
            }
            let picked = choice.unwrap_or_else(|| fresh[0].clone());
            bot.if_button(picked.0)?;
            answered.push(picked.1);
            continue;
        }
        if bot.world.modal.is_some() {
            if completion_open(bot) {
                bot.close_modal()?;
                bot.pump(5)?;
                return Ok(());
            }
            if no_option_since.is_none() {
                no_option_since = Some(bot.world.ticks);
            }
            // A choice page arrives a tick or two after the NPC line: never
            // resume a paused choice, the server falls through to default.
            if bot.world.ticks - no_option_since.unwrap_or(0) < 4 {
                continue;
            }
            if bot.world.modal.as_ref().is_some_and(|modal| modal.layer == "main") {
                bot.close_modal()?;
            } else {
                bot.chat_continue()?;
            }
            no_option_since = None;
            let texts: Vec<String> = {
                let mut all: Vec<String> = bot.world.texts.values().cloned().collect();
                all.sort();
                all
            };
            if texts != still_texts {
                still_texts = texts;
                still_rounds = 0;
            } else if frames.iter().any(|frame| frame.name.starts_with("IF_") || frame.name == "MESSAGE_GAME" || frame.name == "UPDATE_INV_FULL" || frame.name == "UPDATE_INV_PARTIAL") {
                still_rounds = 0;
            } else {
                still_rounds += 1;
            }
            if still_rounds >= 3 {
                // Server already closed the dialogue but its close packet
                // never landed: sync and carry on, verification fails
                // loudly later if this was a mistake.
                bot.close_modal()?;
                bot.pump(5)?;
                return Ok(());
            }
            continue;
        }
        if lingering_closed(bot)? {
            return Ok(());
        }
    }
    Err(ScriptError::Sdk(Error::Timeout(format!("dialog did not close at {}", lifescape_sdk::logline::pos_lxz(bot.position())))))
}

fn lingering_closed(bot: &mut Bot) -> Result<bool, ScriptError> {
    let linger_until = bot.world.ticks + 150;
    let mut silent = 0u32;
    while bot.world.ticks < linger_until {
        let frames = bot.pump(2)?;
        if bot.world.modal.is_some() || completion_open(bot) {
            return Ok(false);
        }
        if frames.iter().any(|frame| frame.name.starts_with("IF_") || frame.name == "MESSAGE_GAME" || frame.name == "UPDATE_INV_FULL" || frame.name == "UPDATE_INV_PARTIAL") {
            silent = 0;
        } else {
            silent += 1;
        }
        if silent >= 3 {
            return Ok(true);
        }
    }
    Ok(bot.world.modal.is_none() && !completion_open(bot))
}

fn finish_dialog_exact(bot: &mut Bot, answers: &[&str], timeout: u64) -> Result<bool, ScriptError> {
    let target = bot.world.ticks + timeout;
    let mut answered: Vec<String> = Vec::new();
    while bot.world.ticks < target {
        bot.pump(5)?;
        let options: Vec<String> = bot.chat_options().into_iter().map(|(_, text)| text).collect();
        let pending: Vec<&str> = answers.iter().copied().filter(|answer| options.contains(&answer.to_string()) && !answered.contains(&answer.to_string())).collect();
        if !pending.is_empty() {
            let picked = answers.iter().find(|answer| pending.contains(answer)).copied().unwrap_or(pending[0]);
            bot.chat_choose(picked)?;
            answered.push(picked.to_string());
        } else if bot.world.modal.is_some() {
            bot.chat_continue()?;
        } else {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Click through plain chat pages until the modal closes or offers a
/// choice. Bounded in ticks; main windows are left for wait_complete.
pub fn drain_dialog(bot: &mut Bot, extra_ticks: u64) -> Result<(), ScriptError> {
    let target = bot.world.ticks + extra_ticks;
    while bot.world.ticks < target {
        if completion_open(bot) {
            return Ok(());
        }
        if bot.world.modal.is_none() {
            if lingering_closed(bot)? {
                return Ok(());
            }
            continue;
        }
        if bot.world.modal.as_ref().is_some_and(|modal| modal.layer == "main") || !bot.chat_options().is_empty() {
            return Ok(());
        }
        bot.chat_continue()?;
        bot.pump(5)?;
    }
    Ok(())
}

/// Operate a loc: approach, click, dismiss the result mesbox.
pub fn operate_loc(bot: &mut Bot, names: &[&str], op: u8, stand: Option<(i32, i32, i32)>) -> Result<(), ScriptError> {
    let (loc_x, loc_z, level, loc) = find_loc(bot, names, 150)?;
    if let Some((stand_x, stand_z, stand_level)) = stand {
        bot.walk_to(stand_x, stand_z, stand_level, 6000)?;
    } else {
        bot.approach(loc_x, loc_z, level, 2, 3000)?;
    }
    bot.op_loc(op, loc_x, loc_z, loc)?;
    wait_ticks(bot, 10)?;
    drain_dialog(bot, 150)
}

/// Use an inventory item on a loc.
pub fn use_item_on_loc(bot: &mut Bot, item_name: &str, loc_names: &[&str]) -> Result<(), ScriptError> {
    let obj = obj_id(item_name)?;
    let (loc_x, loc_z, level, loc) = find_loc(bot, loc_names, 150)?;
    // shortcut: key doors only answer from reach-valid sides; the Rust SDK
    // has no portal table, so try the orthogonal stands nearest-first.
    let mut stands: Vec<(i32, i32)> =
        [(0, 1), (0, -1), (1, 0), (-1, 0)].iter().map(|(dx, dz)| (loc_x + dx, loc_z + dz)).collect();
    stands.sort_by_key(|tile| (tile.0 - bot.world.x).abs() + (tile.1 - bot.world.z).abs());
    let seen = bot.world.messages.len();
    for (stand_x, stand_z) in stands {
        // Dead socket, not a bad side: typed instead of trying stands.
        match bot.walk_to(stand_x, stand_z, level, 1500) {
            Err(error)
                if matches!(
                    error,
                    lifescape_sdk::Error::Interrupted(_) | lifescape_sdk::Error::Io(_) | lifescape_sdk::Error::Login(_)
                ) =>
            {
                return Err(error.into())
            }
            Err(_) => continue,
            Ok(()) => {}
        }
        let (use_com, use_slot) = inv_slot(bot, obj)?;
        bot.op_loc_u(loc_x, loc_z, loc, obj, u16::from(use_slot), use_com)?;
        wait_ticks(bot, 10)?;
        if bot.world.messages[seen..].iter().any(|line| line.to_lowercase().contains("can't reach")) {
            continue;
        }
        break;
    }
    wait_ticks(bot, 10)?;
    drain_dialog(bot, 150)
}

/// Use an inventory item on an NPC (research notes on Sedridor).
pub fn use_item_on_npc(bot: &mut Bot, item_name: &str, npc_name: &str, near: Option<(i32, i32)>) -> Result<(), ScriptError> {
    let obj = obj_id(item_name)?;
    go_to_npc(bot, npc_name, near)?;
    let target = bot.world.ticks + 120;
    while bot.world.ticks < target {
        let Some(slot) = bot.find_npc(npc_name) else {
            bot.pump(5)?;
            continue;
        };
        let Some(npc) = bot.world.npcs.get(&slot) else {
            bot.pump(5)?;
            continue;
        };
        let (npc_x, npc_z) = (npc.x, npc.z);
        if bot.approach(npc_x, npc_z, bot.world.level, 2, 1000).is_err() {
            continue;
        }
        let slot = bot.find_npc(npc_name).unwrap_or(slot);
        let (use_com, use_slot) = inv_slot(bot, obj)?;
        bot.op_npc_u(slot, obj, u16::from(use_slot), use_com)?;
        wait_ticks(bot, 10)?;
        drain_dialog(bot, 150)?;
        return Ok(());
    }
    Err(ScriptError::Sdk(Error::Unreachable(format!("cannot use {item_name} on {npc_name} at {}", lifescape_sdk::logline::pos_lxz(bot.position())))))
}

/// Pick up a named ground item, retrying to a tick bound.
pub fn take_near(bot: &mut Bot, name: &str, timeout: u64) -> Result<(), ScriptError> {
    let target = bot.world.ticks + timeout;
    while bot.world.ticks < target {
        match bot.take(None, Some(name), 1000) {
            Ok(true) => return Ok(()),
            Ok(false) => wait_ticks(bot, 5)?,
            // Dead socket, not an empty floor: typed instead of retrying
            // to the bound and failing "cannot pick up".
            Err(error)
                if matches!(
                    error,
                    lifescape_sdk::Error::Interrupted(_) | lifescape_sdk::Error::Io(_) | lifescape_sdk::Error::Login(_)
                ) =>
            {
                return Err(error.into())
            }
            Err(_) => wait_ticks(bot, 5)?,
        }
    }
    Err(ScriptError::Sdk(Error::Unreachable(format!("cannot pick up {name} at {}", lifescape_sdk::logline::pos_lxz(bot.position())))))
}

/// True once the congratulations message or the completion scroll lands.
pub fn wait_complete(bot: &mut Bot, timeout: u64) -> Result<bool, ScriptError> {
    let target = bot.world.ticks + timeout;
    while bot.world.ticks < target {
        bot.pump(5)?;
        if has_message(bot, "congratulations! quest complete!") {
            return Ok(true);
        }
        if completion_open(bot) {
            bot.close_modal()?;
            bot.pump(5)?;
            return Ok(true);
        }
    }
    Ok(false)
}

/// Approach and attack the nearest named NPC until none is left.
pub fn attack(bot: &mut Bot, names: &[&str], timeout: u64) -> Result<(), ScriptError> {
    let target = bot.world.ticks + timeout;
    while bot.world.ticks < target {
        let mut foes = bot.npcs_named(names);
        if foes.is_empty() {
            return Ok(());
        }
        foes.sort_by_key(|(_, x, z)| (x - bot.world.x).abs() + (z - bot.world.z).abs());
        let (slot, foe_x, foe_z) = foes[0];
        if (foe_x - bot.world.x).abs() + (foe_z - bot.world.z).abs() > 5 {
            // Dead socket, not a far foe: typed instead of pacing.
            if let Err(error) = bot.approach(foe_x, foe_z, bot.world.level, 2, 1500) {
                if matches!(
                    error,
                    lifescape_sdk::Error::Interrupted(_) | lifescape_sdk::Error::Io(_) | lifescape_sdk::Error::Login(_)
                ) {
                    return Err(error.into());
                }
            }
            bot.pump(5)?;
            continue;
        }
        bot.op_npc(2, slot)?;
        wait_ticks(bot, 5)?;
    }
    if bot.npcs_named(names).is_empty() { Ok(()) } else { Err(ScriptError::Sdk(Error::Timeout(format!("target still alive at {}", lifescape_sdk::logline::pos_lxz(bot.position()))))) }
}

/// Wear an item through its Wield op, verifying the worn container.
pub fn wear(bot: &mut Bot, name: &str) -> Result<(), ScriptError> {
    let obj = obj_id(name)?;
    if worn_count(bot, obj) > 0 {
        return Ok(());
    }
    for _ in 0..6 {
        let Ok((com, slot)) = inv_slot(bot, obj) else { break };
        bot.op_held(2, obj, slot, com)?;
        bot.pump(10)?;
        if worn_count(bot, obj) > 0 {
            return Ok(());
        }
    }
    if worn_count(bot, obj) > 0 {
        Ok(())
    } else {
        Err(ScriptError::Sdk(Error::State(format!("cannot wear {name} at {}", lifescape_sdk::logline::pos_lxz(bot.position())))))
    }
}

/// Withdraw every requirement item still missing from the backpack.
pub fn withdraw_requirements(bot: &mut Bot, requirements: &QuestRequirements) -> Result<(), ScriptError> {
    for item in &requirements.items {
        let obj = item.obj_id as u16;
        let have = count(bot, obj);
        if have as i64 >= item.count {
            continue;
        }
        bot.bank_withdraw(obj, (item.count - have as i64) as u32, 60)?;
        let carried = count(bot, obj) as i64;
        if carried < item.count {
            // The real cause, never a bare "not enough" (bh99tw2f
            // 2026-11-14: the units were banked, locked by its listings).
            return Err(crate::fail(
                bot,
                format!(
                    "{}: {carried} carried, {} needed; {} banked unit(s) locked by open market sales",
                    item.item,
                    item.count,
                    bot.locked(obj)
                ),
            ));
        }
    }
    Ok(())
}

/// Walk to the nearest reachable F2P bank booth on this level and open it.
/// Returns the bank contents.
pub fn open_nearest_bank(bot: &mut Bot) -> Result<std::collections::HashMap<u16, u32>, ScriptError> {
    if bot.bank_items().len() > 0 || bot.world.inv.keys().any(|com| {
        gamedata::com_id("bank_main:inv").is_some_and(|bank_com| *com == bank_com)
    }) {
        return Ok(bot.bank_items());
    }
    let mut banks: Vec<gamedata::banks::Bank> = gamedata::banks::all_banks()
        .into_iter()
        .filter(|bank| !bank.members && bank.level as i32 == bot.world.level)
        .collect();
    banks.sort_by_key(|bank| (bank.x as i32 - bot.world.x).abs() + (bank.z as i32 - bot.world.z).abs());
    let mut last_error = String::new();
    for bank in banks.iter().take(6) {
        bot.intend(&format!("walking to bank {},{}", bank.x, bank.z));
        // Dead socket, not a far bank: typed instead of trying banks.
        if let Err(error) = bot.approach(bank.x as i32, bank.z as i32, bank.level as i32, 2, 9000) {
            if matches!(
                error,
                lifescape_sdk::Error::Interrupted(_) | lifescape_sdk::Error::Io(_) | lifescape_sdk::Error::Login(_)
            ) {
                return Err(error.into());
            }
            last_error = format!("bank {},{} unreachable", bank.x, bank.z);
            continue;
        }
        // Prefer the live booth loc when streamed, else the dump's loc id.
        let booth = find_loc(bot, &["bankbooth"], 15).map(|found| (found.0, found.1, found.3)).unwrap_or((bank.x as i32, bank.z as i32, bank.loc_id as u16));
        match bot.open_bank(booth.0, booth.1, booth.2, 60) {
            Ok(true) => {
                bot.intend("reading the bank");
                return Ok(bot.bank_items());
            }
            Ok(false) => last_error = format!("bank {},{} did not open", bank.x, bank.z),
            Err(err) => last_error = err.to_string(),
        }
    }
    Err(ScriptError::Sdk(Error::Unreachable(format!("no reachable bank, last error: {last_error}"))))
}

/// Human quest result for the script log (`quest <key> solved=true`). The
/// worker owns the structured event push; scripts only log.
pub fn report_result(bot: &Bot, quest: &str, solved: bool, error: Option<&str>) {
    match error {
        Some(detail) => bot.log(&format!("quest {quest} solved={solved} error={detail}")),
        None => bot.log(&format!("quest {quest} solved={solved}")),
    }
}

/// What a quest run returns (the worker maps it to the brain's report):
/// success ONLY on a seen completion; a solver error keeps its type
/// (travel, Sdk, Failed); a solver that ran without the completion
/// message fails; requirement gaps block typed (`level:<skill>:<N>`,
/// item names) so the brain files them. Live 2026-11-13: every outcome
/// returned 0, the worker reported `goal_reached` and the brain closed
/// Rune Mysteries done after 17 NoRoute to the Duke.
pub fn quest_outcome(key: &str, solved: bool, error: Option<ScriptError>, gaps: &[String]) -> ScriptResult {
    if !gaps.is_empty() {
        return Err(ScriptError::Blocked { missing: gaps.to_vec() });
    }
    match (solved, error) {
        (true, _) => Ok(0),
        (false, Some(error)) => Err(error),
        (false, None) => Err(ScriptError::Failed(format!("quest {key}: solver ran but no completion message"))),
    }
}

/// Shared requirement gate + solver driver: relogin, junk-free pack, bank
/// top-up, requirement check against live state, solve, completion wait.
// shortcut: no save-file completion merge; the runner trusts live varps only.
pub fn run_requirements(bot: &mut Bot, requirements: &QuestRequirements, solve: impl FnOnce(&mut Bot) -> Result<(), ScriptError>) -> ScriptResult {
    // The quest's objects stay in the pack for the whole run: a market
    // delivery that pauses it banks everything else (live 2026-11-14,
    // bh99tw2f: the Duke's air talisman banked mid-quest, locked there).
    bot.hold_in_pack(&quest_hold_ids(&requirements.key));
    let outcome = run_requirements_held(bot, requirements, solve);
    bot.hold_in_pack(&[]);
    outcome
}

/// Object ids a quest keeps in the pack while it runs (brought items and
/// handed objects, `quest_requirements::reserved_objects`).
pub fn quest_hold_ids(key: &str) -> Vec<u16> {
    gamedata::quest_requirements::reserved_objects(key)
        .iter()
        .filter_map(|(name, _)| gamedata::objs_by_name(name).into_iter().next().map(|obj| obj.obj_id as u16))
        .collect()
}

fn run_requirements_held(bot: &mut Bot, requirements: &QuestRequirements, solve: impl FnOnce(&mut Bot) -> Result<(), ScriptError>) -> ScriptResult {
    bot.relogin()?;
    let _ = bot.pump(10)?;
    // Requirement check against live state: skills, carried items, bank.
    let gaps = requirements_gap(bot, requirements)?;
    if !gaps.is_empty() {
        bot.warn(&format!("{}: requirements not met: {}", requirements.name, gaps.join(", ")));
        report_result(bot, &requirements.key, false, Some("requirements not met"));
        return quest_outcome(&requirements.key, false, None, &gaps);
    }
    if quest_done(bot, requirements) {
        bot.log(&format!("{}: already complete", requirements.name));
        report_result(bot, &requirements.key, true, None);
        return quest_outcome(&requirements.key, true, None, &[]);
    }
    withdraw_requirements(bot, requirements)?;
    bot.close_modal()?;
    bot.pump(5)?;
    match solve(bot) {
        Ok(()) => {
            let solved = wait_complete(bot, 300)? || quest_done(bot, requirements);
            report_result(bot, &requirements.key, solved, None);
            bot.log(&format!("{}: {}", requirements.name, if solved { "completed" } else { "solver ran but no completion message" }));
            quest_outcome(&requirements.key, solved, None, &[])
        }
        Err(err) => {
            bot.warn(&format!("quest solve failed: {err}"));
            report_result(bot, &requirements.key, false, Some(&err.to_string()));
            quest_outcome(&requirements.key, false, Some(err), &[])
        }
    }
}

/// Requirements the bot misses (skills live, items carried, worn or
/// banked): `level:<skill>:<N>` and item names, empty when met.
fn requirements_gap(bot: &mut Bot, requirements: &QuestRequirements) -> Result<Vec<String>, ScriptError> {
    let mut gaps = Vec::new();
    for skill in &requirements.skills {
        let index = skill_index(&skill.skill).unwrap_or(99);
        let level = bot.world.stats.get(&index).map(|(level, _)| *level as i64).unwrap_or(0);
        if level < skill.level {
            gaps.push(format!("level:{}:{}", skill.skill.to_lowercase(), skill.level));
        }
    }
    let mut carried = bot.inventory();
    let mut banked: Option<std::collections::HashMap<u16, u32>> = None;
    for item in &requirements.items {
        let have = carried.get(&(item.obj_id as u16)).copied().unwrap_or(0) as i64 + worn_count(bot, item.obj_id as u16) as i64;
        if have >= item.count {
            continue;
        }
        // Top up from the bank before failing the gate (one visit).
        if banked.is_none() {
            banked = Some(open_nearest_bank(bot)?);
            carried = bot.inventory();
        }
        let in_bank = banked.as_ref().and_then(|bank| bank.get(&(item.obj_id as u16)).copied()).unwrap_or(0) as i64;
        let total = carried.get(&(item.obj_id as u16)).copied().unwrap_or(0) as i64 + worn_count(bot, item.obj_id as u16) as i64 + in_bank;
        if total < item.count {
            gaps.push(item.item.clone());
        }
    }
    Ok(gaps)
}

fn quest_done(bot: &Bot, requirements: &QuestRequirements) -> bool {
    !requirements.completion_varps.is_empty()
        && requirements.completion_varps.iter().all(|(varp, value)| bot.world.varps.get(&(*varp as u16)).copied().unwrap_or(0) as i64 == *value)
}

pub(crate) fn skill_index(name: &str) -> Option<u8> {
    // Mirrors lifescape SKILL_INDEX order.
    const ORDER: [&str; 21] = [
        "attack", "defence", "strength", "hitpoints", "ranged", "prayer", "magic", "cooking", "woodcutting",
        "fletching", "fishing", "firemaking", "crafting", "smithing", "mining", "herblore", "agility",
        "thieving", "slayer", "farming", "runecraft",
    ];
    ORDER.iter().position(|skill| *skill == name.to_lowercase()).map(|index| index as u8)
}

#[cfg(test)]
mod tests {
    use super::{quest_outcome, stale_modal_before_click, take_near};
    use crate::tables_live::attach_live_tables;
    use crate::ScriptError;
    use lifescape_sdk::world::Modal;
    use lifescape_sdk::Bot;

    /// Live 2026-11-13 (bxkchh6x, sara_miller): `quest_rune_mysteries` hit
    /// 17 NoRoute to the Duke, logged `solved=false` and returned 0, so
    /// the worker reported `goal_reached` and the brain closed the quest
    /// node done. Only a seen completion is a success; a solver error
    /// keeps its type, a silent solver fails, a gap blocks typed.
    #[test]
    fn only_a_completed_quest_reports_success() {
        assert!(matches!(quest_outcome("runemysteries", true, None, &[]), Ok(0)));
        let route = ScriptError::Sdk(lifescape_sdk::Error::Unreachable("no route to the duke".to_string()));
        assert!(matches!(quest_outcome("runemysteries", false, Some(route), &[]), Err(ScriptError::Sdk(_))));
        assert!(matches!(quest_outcome("runemysteries", false, None, &[]), Err(ScriptError::Failed(_))));
        let gaps = vec!["level:crafting:31".to_string(), "soft_clay".to_string()];
        assert!(matches!(quest_outcome("hetty", false, None, &gaps), Err(ScriptError::Blocked { missing }) if missing == gaps));
    }

    /// nina_rhodes / frank_lane (Terrova, %tutorial 630): the tab click had
    /// already opened Terrova's dialogue, the talk click read it as its own
    /// answer, the server closed it and the real one opened unanswered.
    /// Chat and main modals are closed before the click; overlays stay.
    #[test]
    fn open_dialog_before_npc_click_is_stale() {
        let chat = Modal { layer: "chat".to_string(), interface_id: 4882 };
        assert!(stale_modal_before_click(Some(&chat)), "chat box before the click is not the answer");
        let main = Modal { layer: "main".to_string(), interface_id: 5292 };
        assert!(stale_modal_before_click(Some(&main)), "server closes main interfaces on op_npc too");
        let overlay = Modal { layer: "overlay".to_string(), interface_id: 197 };
        assert!(!stale_modal_before_click(Some(&overlay)), "wilderness overlay is informational");
        assert!(!stale_modal_before_click(None), "nothing open: plain click");
    }

    /// No socket and no such item: the pickup fails typed (the first pump
    /// already reports the dead socket) instead of retrying to the bound
    /// and failing "cannot pick up".
    #[test]
    fn take_near_offline_aborts_typed() {
        let mut bot = Bot::new("127.0.0.1", 43594, ".", ".");
        attach_live_tables(&mut bot);
        bot.world.level = 0;
        bot.world.x = 3220;
        bot.world.z = 3220;
        let error = take_near(&mut bot, "logs", 60).expect_err("dead socket aborts typed");
        assert!(!error.to_string().contains("cannot pick up"), "no masking, got: {error}");
    }
}

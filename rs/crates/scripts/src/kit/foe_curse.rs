//! A curse as a complement to the fight (user 2026-11-25: « les
//! malédictions sont censées être utilisées en complément »): before a
//! melee or ranged fighter engages a NEW foe it casts one F2P debuff on
//! it (confuse lowers the foe's attack, weaken its strength, curse its
//! defence): magic XP per cast and a weakened foe. One cast per foe, never
//! on a foe already lowered (it refuses until its stat regenerates, one
//! point per 100 ticks), never a block: no level, no runes, a splash, a
//! refusal ("already lowered", foe held by another player, "I'm already
//! under attack!") all go straight on to the melee attack. Bind holds the
//! foe (no fight) and is never cast here. Server rules and refusals:
//! `kit::curse_camp`; the standalone camp session is retired.

#![forbid(unsafe_code)]

use lifescape_gamedata::npc_combat::NpcCombat;
use lifescape_sdk::Bot;

use crate::kit::curse_camp::{curse_refusal, CurseRefusal, CURSE_LAND_TICKS};
use crate::ScriptError;

/// Casts a combat bank trip stocks runes for (runes stack: a few slots).
pub const CASTS_PER_LOAD: i64 = 40;
/// Ticks a cast gets to answer (XP or a refusal line).
const ANSWER_TICKS: u64 = CURSE_LAND_TICKS;
const MAGIC_STAT: u8 = 6;

/// The debuffs a fight casts and the stat of the foe each lowers.
const DEBUFFS: [(&str, &str); 3] = [("confuse", "attack"), ("weaken", "strength"), ("curse", "defence")];

/// What a cast before the attack came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CastResult {
    /// XP paid: landed or splashed.
    Landed,
    /// The server refused it (the fight goes on).
    Refused(CurseRefusal),
    /// No XP and no refusal line within the answer window.
    NoReply,
    /// No cast tried (no level, no runes, taken foe, magic style...).
    Skipped,
}

fn foe_stat(stat: &str, foe: &NpcCombat) -> i64 {
    match stat {
        "attack" => foe.attack,
        "strength" => foe.strength,
        _ => foe.defence,
    }
}

/// F2P debuffs (level, name) a fight may cast at magic `level`.
fn castable(level: i64) -> Vec<(i64, &'static str, &'static str)> {
    DEBUFFS
        .iter()
        .filter_map(|(spell, stat)| {
            let row = lifescape_gamedata::spells::by_name(spell).into_iter().find(|row| !row.members && row.npc_debuff())?;
            (row.level <= level).then_some((row.level, *spell, *stat))
        })
        .collect()
}

/// The debuff that helps most against `foe`: the one lowering its
/// highest combat stat among those `funded` (ties: the higher level);
/// an unknown foe takes the highest-level one.
pub fn choose_debuff(level: i64, foe: Option<&NpcCombat>, funded: &dyn Fn(&str) -> bool) -> Option<String> {
    castable(level)
        .into_iter()
        .filter(|(_, spell, _)| funded(spell))
        .max_by_key(|(spell_level, _, stat)| (foe.map_or(0, |foe| foe_stat(stat, foe)), *spell_level))
        .map(|(_, spell, _)| spell.to_string())
}

/// Runes a bank trip loads for `CASTS_PER_LOAD` casts of the debuffs
/// open at `level` (per rune, the most any of them burns per cast).
pub fn load_runes(level: i64) -> Vec<(String, i64)> {
    let mut out: Vec<(String, i64)> = Vec::new();
    for (_, spell, _) in castable(level) {
        for (rune, count) in crate::activities::enchant_teleport::spell_runes(spell) {
            match out.iter_mut().find(|(known, _)| *known == rune) {
                Some(row) => row.1 = row.1.max(count * CASTS_PER_LOAD),
                None => out.push((rune, count * CASTS_PER_LOAD)),
            }
        }
    }
    out
}

/// True when the bot could cast a debuff by level but holds the runes of
/// none (a worn staff pays its element): the fight logs it once and goes
/// on without curses.
pub(crate) fn lacks_runes(bot: &Bot) -> bool {
    if bot.combat_style == "magic" {
        return false;
    }
    let open = castable(crate::activities::magic_style::magic_level(bot));
    !open.is_empty() && open.iter().all(|(_, spell, _)| !crate::kit::magic::spell_shortfall(bot, &crate::activities::enchant_teleport::spell_runes(spell)).is_empty())
}

/// Debuff to cast on the foe in `slot` now: `None` for a magic run (it
/// casts its own spells), no level, no runes in the pack (a worn staff
/// pays its element) or a foe already lowered or held by another player.
pub(crate) fn plan_cast(bot: &Bot, slot: u16) -> Option<String> {
    if bot.combat_style == "magic" {
        return None;
    }
    let level = crate::activities::magic_style::magic_level(bot);
    let name = crate::kit::strike::target_npc_name(bot, slot);
    let foe = name.as_deref().and_then(lifescape_gamedata::npc_combat::by_name);
    let funded = |spell: &str| crate::kit::magic::spell_shortfall(bot, &crate::activities::enchant_teleport::spell_runes(spell)).is_empty() && !crate::activities::curse::taken_foe(bot, slot, spell);
    choose_debuff(level, foe.as_ref(), &funded)
}

/// Casts the debuff on the fresh foe in `slot`, if one is plannable, and
/// reports the answer; the caller attacks whatever it was.
pub(crate) fn curse_foe(bot: &mut Bot, slot: u16) -> Result<CastResult, ScriptError> {
    let Some(spell) = plan_cast(bot, slot) else { return Ok(CastResult::Skipped) };
    let Ok(com) = crate::kit::magic::spell_com(bot, &spell) else { return Ok(CastResult::Skipped) };
    let xp_before = magic_xp(bot);
    let seen = bot.world.messages.len();
    bot.op_npc_t(slot, com)?;
    let deadline = bot.world.ticks + ANSWER_TICKS;
    while bot.world.ticks < deadline {
        bot.pump(1)?;
        if magic_xp(bot) > xp_before {
            bot.log(&format!("cast {spell} on npc {slot} before the attack"));
            return Ok(CastResult::Landed);
        }
        if let Some(refusal) = bot.world.messages.get(seen..).unwrap_or(&[]).iter().find_map(|line| curse_refusal(line)) {
            bot.warn(&format!("{spell} on npc {slot} refused ({refusal:?}), attacking"));
            return Ok(CastResult::Refused(refusal));
        }
    }
    Ok(CastResult::NoReply)
}

fn magic_xp(bot: &Bot) -> i32 {
    bot.world.stats.get(&MAGIC_STAT).map(|(_, xp)| *xp).unwrap_or(0)
}

#[cfg(test)]
#[path = "foe_curse_tests.rs"]
mod tests;

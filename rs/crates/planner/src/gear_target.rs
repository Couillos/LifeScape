//! The combat frame of the gear plan (user 2026-11-25: « la force
//! uniquement ne suffit pas, y'a aussi l'attaque, le type de dégât en
//! fonction de l'ennemi »): the foes a bot fights or climbs toward, and
//! what a worn set is worth against them, by the server's own exchange
//! model (`gamedata::melee_math::estimate`: hit odds against the foe's
//! stab/slash/crush defences, max hit, damage taken).
//!
//! Targets come from the melee ladder (`gamedata::melee_ladder::rate`,
//! the camp picker the fight loop uses): the best rung the bot works now
//! (weight 2) and the nearest rung above it that it does not survive yet
//! (weight 1, the one it is climbing toward). Gates are assumed passed
//! (dependencies, not dangers), like `combat::rung_fit`.
//!
//! Worth of a set against one foe = combat xp per tick, minus
//! `HP_XP_WEIGHT` xp per hitpoint taken per tick (food, deaths, reach).
//! Gross damage, never net of regeneration (live 2026-11-25: net of the
//! 1 hp/100 ticks regen most worked camps cost nothing, so armour was
//! worth 0 and only weapons and strength amulets were wanted).

use lifescape_gamedata::equipment::Wearable;
use lifescape_gamedata::gear::Style;
use lifescape_gamedata::melee_ladder::{rate, Holdings, DEFAULT_HEAL, MAX_FOOD};
use lifescape_gamedata::melee_math::{estimate, Fighter, BRONZE_ARROW_STRENGTH};
use lifescape_gamedata::npc_combat::NpcCombat;

/// Combat xp one hitpoint lost per tick is worth: a quarter-ish of the
/// xp a decent camp pays per tick, so a set that bleeds half as much
/// counts as well as a modest speed-up.
pub const HP_XP_WEIGHT: f64 = 8.0;

/// A foe and how much it counts.
#[derive(Debug, Clone, Copy)]
pub struct Target {
    pub npc: NpcCombat,
    pub weight: f64,
}

/// A bot's levels, offense and foes: values any worn set.
#[derive(Debug, Clone)]
pub struct Frame {
    style: Style,
    base: Fighter,
    ranged: i64,
    magic: i64,
    spell: (i64, f64),
    arrows: i64,
    targets: Vec<Target>,
}

fn level(levels: &[(&str, i64)], skill: &str, default: i64) -> i64 {
    levels.iter().find(|(name, _)| *name == skill).map_or(default, |(_, value)| *value)
}

fn sum_attack(gear: &[Wearable], kind: &str) -> i64 {
    gear.iter().flat_map(|piece| piece.attack.iter()).filter(|(name, _)| name == kind).map(|(_, bonus)| *bonus).sum()
}

/// Strongest F2P combat spell the magic level casts: (max hit, base xp).
fn best_spell(magic: i64) -> (i64, f64) {
    lifescape_gamedata::spells::all_spells()
        .into_iter()
        .filter(|row| !row.members && row.level <= magic)
        .filter_map(|row| row.maxhit.map(|hit| (hit, row.xp as f64 / 10.0)))
        .max_by_key(|(hit, _)| *hit)
        .unwrap_or((0, 0.0))
}

impl Frame {
    /// A frame without foes (`has_targets` false: the plan falls back to
    /// the flat style score). Arrows: the best worn/owned one, bronze else.
    pub fn new(style: Style, levels: &[(&str, i64)], owned: &[Wearable]) -> Frame {
        let hitpoints = level(levels, "hitpoints", 10).max(10);
        let (attack, strength, defence) = (level(levels, "attack", 1), level(levels, "strength", 1), level(levels, "defence", 1));
        let (ranged, magic, prayer) = (level(levels, "ranged", 1), level(levels, "magic", 1), level(levels, "prayer", 1));
        let combat = crate::combat::combat_level(&crate::combat::BaseLevels {
            attack: attack.clamp(1, 99) as u8,
            strength: strength.clamp(1, 99) as u8,
            defence: defence.clamp(1, 99) as u8,
            hitpoints: hitpoints.clamp(10, 99) as u8,
            ranged: ranged.clamp(1, 99) as u8,
            prayer: prayer.clamp(1, 99) as u8,
            magic: magic.clamp(1, 99) as u8,
        });
        let arrows = owned.iter().map(|piece| piece.rangebonus).filter(|bonus| *bonus >= 0).max().unwrap_or(BRONZE_ARROW_STRENGTH);
        Frame { style, base: Fighter::naked(attack, strength, defence, hitpoints, i64::from(combat)), ranged, magic, spell: best_spell(magic), arrows, targets: Vec::new() }
    }

    /// The frame with explicit foes (tests, callers that know them).
    pub fn with_targets(mut self, targets: Vec<Target>) -> Frame {
        self.targets = targets;
        self
    }

    /// The frame with the foes the ladder rates for this bot wearing `worn`.
    pub fn for_bot(style: Style, levels: &[(&str, i64)], worn: &[Wearable]) -> Frame {
        let frame = Frame::new(style, levels, worn);
        let targets = frame.ladder_targets(worn);
        frame.with_targets(targets)
    }

    pub fn has_targets(&self) -> bool {
        !self.targets.is_empty()
    }

    pub fn targets(&self) -> &[Target] {
        &self.targets
    }

    /// The fighter wearing `gear` with this frame's offense.
    pub fn fighter(&self, gear: &[Wearable]) -> Fighter {
        let melee = self.base.wearing(gear);
        match self.style {
            Style::Melee => melee,
            Style::Ranged => melee.shooting(self.ranged, sum_attack(gear, "range"), self.arrows),
            Style::Magic => melee.casting(self.magic, sum_attack(gear, "magic"), self.spell.0, self.spell.1),
        }
    }

    /// What `gear` is worth against the targets (module doc); 0 with none.
    pub fn worth(&self, gear: &[Wearable]) -> f64 {
        let fighter = self.fighter(gear);
        self.targets
            .iter()
            .filter_map(|target| estimate(&fighter, &target.npc, 0.0).map(|found| target.weight * (found.xp_per_tick - HP_XP_WEIGHT * found.damage_per_kill / found.cycle_ticks)))
            .sum()
    }

    fn ladder_targets(&self, worn: &[Wearable]) -> Vec<Target> {
        let holdings = Holdings { food_count: MAX_FOOD, best_heal: DEFAULT_HEAL, coins: u32::MAX, brass_key: true, east_of_toll: true };
        let rated = rate(&self.fighter(worn), &holdings);
        let now = rated.iter().filter(|row| row.refused.is_none()).max_by(|left, right| left.value.total_cmp(&right.value));
        let floor = now.map_or(0.0, |row| row.value);
        // The nearest step up: the least valuable rung still better than
        // the best one worked, which the bot does not survive yet.
        let next = rated.iter().filter(|row| row.refused.is_some() && row.value > floor).min_by(|left, right| left.value.total_cmp(&right.value));
        [(now, 2.0), (next, 1.0)]
            .into_iter()
            .filter_map(|(row, weight)| row.and_then(|row| lifescape_gamedata::npc_combat::by_name(row.rung.npc)).map(|npc| Target { npc, weight }))
            .collect()
    }
}

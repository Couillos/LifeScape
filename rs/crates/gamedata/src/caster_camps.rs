//! Caster camps: F2P spots whose NPCs cast instead of swinging, so the
//! melee ladder (`melee_ladder::RUNGS`) never rates them, yet they are the
//! only drop tables of the mage robes (black robe: dark wizards; wizards'
//! robe and hat: the Wizards' Tower wizards). A drop farm may hunt one when
//! the bot survives the spell (`survives`); the melee executor fights them
//! by explicit spot key (`melee <spot> --want <item>`), never the training
//! ladder.
//!
//! Spell max hits come from the server scripts: young dark wizards
//! `water_strike` and bearded ones `earth_strike`
//! (`content/scripts/npc/scripts/dark_wizard.rs2`, max hit 4 and 6 in
//! `magic_spell_table`), the Wizards' Tower wizards `fire_strike` forced to
//! 4 (`area_wizard_tower/scripts/wizard.rs2`).

use crate::melee_ladder::{BURST_HITS, EAT_FRACTION};

/// Max hit of the spell a caster NPC throws (debugname), `None` for any
/// NPC that is no caster.
pub fn spell_max_hit(npc: &str) -> Option<i64> {
    Some(match npc {
        "young_dark_wizard" | "wizard" => 4,
        "bearded_dark_wizard" => 6,
        _ => return None,
    })
}

/// Biggest spell max hit among a spot's NPCs; `None` unless every NPC of
/// the spot is a caster (a mixed camp is a melee one).
pub fn camp_max_hit(spot_key: &str) -> Option<i64> {
    let spot = crate::combat_spots::by_key(spot_key)?;
    let hits: Option<Vec<i64>> = spot.npc_names.iter().map(|name| spell_max_hit(name)).collect();
    hits?.into_iter().max()
}

/// True when `spot_key` is a caster camp.
pub fn is_caster_camp(spot_key: &str) -> bool {
    camp_max_hit(spot_key).is_some()
}

/// True when a bot of `hitpoints` base hitpoints survives the camp: the
/// loop's burst rule (two max hits from the eat line stay alive), the same
/// one the ladder applies to melee rungs.
pub fn survives(spot_key: &str, hitpoints: i64) -> bool {
    camp_max_hit(spot_key).is_some_and(|max_hit| ((BURST_HITS * max_hit) as f64) < hitpoints.max(10) as f64 * EAT_FRACTION)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dark_wizards_and_wizards_are_caster_camps() {
        assert_eq!(camp_max_hit("dark_wizards"), Some(6));
        assert_eq!(camp_max_hit("wizards"), Some(4));
        assert!(!is_caster_camp("cows") && !is_caster_camp("men"));
        assert!(!survives("dark_wizards", 10), "a fresh bot dies to earth strike");
        assert!(survives("dark_wizards", 30));
        assert!(survives("wizards", 20));
    }
}

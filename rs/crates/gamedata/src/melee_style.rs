//! Melee combat style: which button a fighter presses, hence which
//! damage type its swings use and which invisible boost its rolls get.
//! One table for the fight script (`kit::style`), the gear ranking and
//! the exchange model (`melee_math::Fighter::wearing`), so the weapon a
//! bot wears is judged with the style it will actually fight in.
//!
//! Server truth (`content/scripts/skill_combat`): `combat.dbrow` gives
//! every weapon category a table of buttons (damage type and damage style
//! per button); `combat_get_damagestyle_bonuses` turns the damage style
//! into the effective-level boost: accurate +3 attack, aggressive +3
//! strength, defensive +3 defence, controlled +1 each.
//!
//! The pressed button (user 2026-11-26: « le style de combat
//! sélectionné »): controlled when the category offers it, else the
//! weakest of attack/strength/defence (`pressed_skill`).

#![forbid(unsafe_code)]

/// Index of a damage type in `[stab, slash, crush]` triples.
pub const STAB: usize = 0;
pub const SLASH: usize = 1;
pub const CRUSH: usize = 2;

/// Categories whose table has a controlled button (`combat.dbrow`:
/// slash, spear, polearm, spiked, claws). Unarmed has none.
pub fn offers_controlled(category: &str) -> bool {
    matches!(category, "weapon_slash" | "weapon_spiked" | "weapon_claws" | "weapon_spear" | "weapon_polearm")
}

/// Weakest of attack/strength/defence (ties: attack, then strength).
pub fn weakest(attack: i64, strength: i64, defence: i64) -> &'static str {
    if attack <= strength && attack <= defence {
        "attack"
    } else if strength <= defence {
        "strength"
    } else {
        "defence"
    }
}

/// The skill the bot's button trains with this category at these levels.
pub fn pressed_skill(category: &str, attack: i64, strength: i64, defence: i64) -> &'static str {
    if offers_controlled(category) {
        "controlled"
    } else {
        weakest(attack, strength, defence)
    }
}

/// Damage type the pressed button deals, per category (`combat.dbrow`
/// damagetype rows: slash_table acc/agg/con/def on slash/slash/stab/
/// slash, stab_table on stab/stab/slash/stab, blunt all crush, axe_table
/// slash/slash/crush/slash, pickaxe stab, spear all controlled on stab,
/// spiked_table crush/crush/stab/crush, claws like slash, polearm_table
/// con/agg/def on stab/slash/stab, unarmed and staff crush). `None`:
/// unknown category (bows, thrown weapons).
pub fn damage_key(category: &str, skill: &str) -> Option<&'static str> {
    match (category, skill) {
        ("weapon_slash" | "weapon_claws", "controlled") => Some("stab"),
        ("weapon_slash" | "weapon_claws", _) => Some("slash"),
        ("weapon_stab", _) => Some("stab"),
        ("weapon_blunt", _) => Some("crush"),
        ("weapon_axe" | "weapon_2h_sword", _) => Some("slash"),
        ("weapon_scythe", "strength") => Some("stab"),
        ("weapon_scythe", _) => Some("slash"),
        ("weapon_pickaxe", _) => Some("stab"),
        ("weapon_spear", _) => Some("stab"),
        ("weapon_spiked", "controlled") => Some("stab"),
        ("weapon_spiked", _) => Some("crush"),
        ("weapon_polearm", "controlled") => Some("stab"),
        ("weapon_polearm", "defence") => Some("stab"),
        ("weapon_polearm", _) => Some("slash"),
        ("unarmed", _) => Some("crush"),
        _ => None,
    }
}

/// `damage_key` as an index into `[stab, slash, crush]`.
pub fn damage_index(category: &str, skill: &str) -> Option<usize> {
    match damage_key(category, skill)? {
        "stab" => Some(STAB),
        "slash" => Some(SLASH),
        _ => Some(CRUSH),
    }
}

/// Invisible effective-level boost `[attack, strength, defence]` of the
/// pressed skill (`combat_get_damagestyle_bonuses`).
pub fn style_bonus(skill: &str) -> [i64; 3] {
    match skill {
        "attack" => [3, 0, 0],
        "strength" => [0, 3, 0],
        "defence" => [0, 0, 3],
        _ => [1, 1, 1],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The boost follows the button, the button follows the category.
    #[test]
    fn pressed_button_sets_damage_type_and_boost() {
        assert_eq!(pressed_skill("weapon_slash", 40, 90, 90), "controlled");
        assert_eq!(pressed_skill("weapon_blunt", 80, 80, 80), "attack", "ties: attack");
        assert_eq!(pressed_skill("weapon_axe", 80, 70, 75), "strength");
        assert_eq!(damage_index("weapon_blunt", "attack"), Some(CRUSH));
        assert_eq!(damage_index("weapon_axe", "strength"), Some(SLASH));
        assert_eq!(damage_index("weapon_slash", "controlled"), Some(STAB), "controlled scimitar stabs");
        assert_eq!(damage_index("weapon_bow", "attack"), None);
        assert_eq!(style_bonus("strength"), [0, 3, 0]);
        assert_eq!(style_bonus("controlled"), [1, 1, 1]);
    }
}

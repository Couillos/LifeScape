use super::{choose_debuff, curse_foe, load_runes, plan_cast, CastResult, CASTS_PER_LOAD};
use lifescape_sdk::Bot;

/// A melee bot at magic `level` carrying `pack`.
fn fighter(level: u8, pack: &[(&str, u32)]) -> Bot {
    let mut bot = crate::kit::spell_load::tests::stocked_bot(pack, &[]);
    bot.world.stats.insert(crate::activities::magic_style::MAGIC_STAT, (level, 0));
    bot.combat_style = "melee".to_string();
    bot
}

const CURSE_PACK: [(&str, u32); 3] = [("waterrune", 60), ("earthrune", 60), ("bodyrune", 60)];

#[test]
fn the_debuff_lowers_the_foes_highest_stat_among_the_funded_ones() {
    let cow = lifescape_gamedata::npc_combat::by_name("cow").expect("cow in the dump");
    let strong_defence = lifescape_gamedata::npc_combat::NpcCombat { attack: 5, strength: 5, defence: 40, ..cow };
    let strong_arm = lifescape_gamedata::npc_combat::NpcCombat { attack: 5, strength: 40, defence: 5, ..cow };
    let all = |_: &str| true;
    assert_eq!(choose_debuff(30, Some(&strong_defence), &all).as_deref(), Some("curse"));
    assert_eq!(choose_debuff(30, Some(&strong_arm), &all).as_deref(), Some("weaken"));
    assert_eq!(choose_debuff(30, None, &all).as_deref(), Some("curse"), "unknown foe: the highest level");
    assert_eq!(choose_debuff(12, Some(&strong_defence), &all).as_deref(), Some("weaken"), "curse needs 19");
    assert_eq!(choose_debuff(5, None, &all).as_deref(), Some("confuse"));
    assert_eq!(choose_debuff(2, None, &all), None, "below confuse");
    assert_eq!(choose_debuff(30, Some(&strong_defence), &|spell: &str| spell != "curse").as_deref(), Some("weaken"), "unfunded curse skipped");
    assert_eq!(choose_debuff(30, None, &|_: &str| false), None);
}

#[test]
fn a_fresh_foe_gets_a_cast_when_level_and_runes_allow_it() {
    let bot = fighter(30, &CURSE_PACK);
    assert!(plan_cast(&bot, 1).is_some_and(|spell| ["confuse", "weaken", "curse"].contains(&spell.as_str())));
}

#[test]
fn no_cast_without_level_runes_or_for_a_magic_run() {
    assert_eq!(plan_cast(&fighter(1, &CURSE_PACK), 1), None, "magic 1");
    assert_eq!(plan_cast(&fighter(30, &[("waterrune", 60)]), 1), None, "no earth, no body");
    assert_eq!(plan_cast(&fighter(30, &[]), 1), None, "empty pack");
    let mut magic = fighter(30, &CURSE_PACK);
    magic.combat_style = "magic".to_string();
    assert_eq!(plan_cast(&magic, 1), None, "a magic run casts its own spells");
}

/// No plannable cast is no click, no wait, no error: the attack follows.
#[test]
fn a_skipped_cast_goes_straight_to_the_attack() {
    let mut bot = fighter(30, &[]);
    let before = bot.world.ticks;
    assert_eq!(curse_foe(&mut bot, 1).expect("never an error"), CastResult::Skipped);
    assert_eq!(bot.world.ticks, before, "no tick spent");
}

#[test]
fn the_load_is_forty_casts_of_the_open_debuffs() {
    assert!(load_runes(2).is_empty());
    let runes = load_runes(30);
    let water = runes.iter().find(|(name, _)| name == "waterrune").map(|(_, units)| *units).unwrap_or(0);
    assert!(water >= 2 * CASTS_PER_LOAD, "{runes:?}");
    assert!(runes.iter().any(|(name, _)| name == "earthrune") && runes.iter().any(|(name, _)| name == "bodyrune"), "{runes:?}");
}

#[test]
fn a_refusal_line_is_the_answer_the_fight_goes_on_from() {
    use crate::kit::curse_camp::{curse_refusal, CurseRefusal};
    assert_eq!(curse_refusal("Your foe's attack has already been lowered."), Some(CurseRefusal::Lowered));
    assert_eq!(curse_refusal("I'm already under attack!"), Some(CurseRefusal::UnderAttack));
    assert_eq!(curse_refusal("Someone else is fighting that."), Some(CurseRefusal::Taken));
}

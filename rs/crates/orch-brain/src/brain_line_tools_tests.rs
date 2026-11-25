//! The tools a better line needs stay off every sale (user 2026-11-24).

use lifescape_planner::guide_feasible::BotState;
use lifescape_planner::guide_model::{Confidence, Prereqs, Supply, TrainingRow};
use lifescape_planner::{Archetype, GoalKind, Life, Profile};

fn life() -> Life {
    Life {
        schema: 1,
        account: "runner".to_string(),
        created_at: 0,
        seed: 3,
        profile: Profile::new(false, 0.5, 0.5, 3, Archetype::Producer),
        goal: GoalKind::MaxSkills { skills: vec!["runecraft".to_string()], level: 60 },
        nodes: Vec::new(),
        engagement: None,
        active: None,
        history: Vec::new(),
        ambition: None,
        goal_origin: None,
        memory: Default::default(),
    }
}

fn rune_line(rune: &str, talisman: &str, xp_6000: f64) -> TrainingRow {
    TrainingRow {
        skill: "runecraft".to_string(),
        band: 56,
        method: format!("runecraft:{rune}"),
        style: String::new(),
        site: None,
        tool: String::new(),
        supply: Supply::Market,
        prereqs: Prereqs { tools: vec![talisman.to_string()], ..Prereqs::default() },
        xp_6000,
        coins_6000: 0.0,
        coins_per_xp: 0.0,
        converted_ticks_6000: 0.0,
        effective_xp_6000: xp_6000,
        ticks_to_band_end: None,
        other_xp_6000: Vec::new(),
        quest_xp: 0.0,
        quest_ticks: None,
        flows: Vec::new(),
        routes: Vec::new(),
        confidence: Confidence { runs: 9, ..Confidence::default() },
        price_confidence: "traded",
        priced: true,
    }
}

fn kept(lines: &[TrainingRow], held: &[&str], asks: &[(&str, f64)]) -> Vec<String> {
    let level_of = |_: &str| 60u8;
    let held_units = |item: &str| f64::from(u8::from(held.contains(&item)));
    let asked = |item: &str| asks.iter().find(|(name, _)| *name == item).map(|(_, units)| *units);
    let bot = BotState { level_of: &level_of, combat: 126, quests_done: &[], held: &held_units, coins: Some(1_000.0), ironman: false, asks: &asked };
    super::better_line_tools(lines, &life(), Some(0.2), &bot)
}

#[test]
fn a_runecrafter_keeps_the_talisman_of_the_faster_line() {
    let lines = [rune_line("airrune", "air_talisman", 2771.0), rune_line("bodyrune", "body_talisman", 3803.0), rune_line("earthrune", "earth_talisman", 2000.0)];
    let found = kept(&lines, &["air_talisman", "body_talisman", "earth_talisman"], &[]);
    assert_eq!(found, vec!["body_talisman".to_string()], "the best line it can work, the slower air and earth ones sell");
    // Working on air with a body talisman not held yet: nothing to keep but
    // air; the faster line's tool is bought, not sold.
    assert_eq!(kept(&lines[..2], &["air_talisman"], &[("body_talisman", 496.0)]), vec!["air_talisman".to_string(), "body_talisman".to_string()]);
    let better = [rune_line("airrune", "air_talisman", 2771.0), rune_line("bodyrune", "body_talisman", 3803.0)];
    assert_eq!(kept(&better, &["air_talisman", "body_talisman"], &[]), vec!["body_talisman".to_string()]);
}

#[test]
fn a_slower_line_or_a_bot_without_lines_keeps_nothing_extra() {
    let slow = [rune_line("airrune", "air_talisman", 3000.0), rune_line("earthrune", "earth_talisman", 2000.0)];
    assert_eq!(kept(&slow, &["air_talisman", "earth_talisman"], &[]), vec!["air_talisman".to_string()], "the slower earth line sells its talisman");
    assert!(kept(&[], &["body_talisman"], &[]).is_empty());
}

#[test]
fn the_trained_skills_come_from_the_goal() {
    assert!(super::trained_skills(&life()).contains(&"runecraft".to_string()));
}

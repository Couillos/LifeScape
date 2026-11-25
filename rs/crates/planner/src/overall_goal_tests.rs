//! The overall bot's currency and draw rules (user 2026-11-24).

use super::*;

/// 100 ticks per XP at every level: a slow line; `fast` ones are listed by skill.
fn lines(fast: &'static [(&'static str, f64)]) -> impl Fn(&str, u8) -> Option<Line> {
    move |skill: &str, _level: u8| Some(Line { coins_per_xp: 0.0, ticks_per_xp: fast.iter().find(|(name, _)| *name == skill).map(|(_, ticks)| *ticks).unwrap_or(2.0) })
}

fn buy_lines(coins_per_xp: f64, ticks_per_xp: f64) -> impl Fn(&str, u8) -> Option<Line> {
    move |skill: &str, _level: u8| (skill == "firemaking").then_some(Line { coins_per_xp, ticks_per_xp })
}

fn levels_all(level: u8) -> impl Fn(&str) -> u8 {
    move |_: &str| level
}

#[test]
fn the_currency_is_levels_until_every_skill_is_99_then_xp() {
    assert_eq!(Currency::of(&levels_all(98)), Currency::Levels);
    assert_eq!(Currency::of(&|skill: &str| if skill == "mining" { 98 } else { 99 }), Currency::Levels);
    assert_eq!(Currency::of(&levels_all(99)), Currency::Xp);
}

#[test]
fn the_direct_climb_takes_the_cheapest_next_level_not_just_the_lowest() {
    // Same line speed: the lowest skill has the cheapest next level.
    let level_of = |skill: &str| if skill == "crafting" { 44 } else { 60 };
    let climb = direct_climb(Currency::Levels, &level_of, &[], &lines(&[])).unwrap();
    assert_eq!((climb.skill.as_str(), climb.from, climb.target), ("crafting", 44, 50));
    // A line ten times faster at level 60 beats the lowest skill.
    let climb = direct_climb(Currency::Levels, &level_of, &[], &lines(&[("mining", 0.1)])).unwrap();
    assert_eq!(climb.skill, "mining");
    // A banned skill is left out.
    let climb = direct_climb(Currency::Levels, &level_of, &["crafting".to_string()], &lines(&[])).unwrap();
    assert_ne!(climb.skill, "crafting");
}

#[test]
fn at_all_99_the_climb_is_the_fastest_xp_line() {
    let climb = direct_climb(Currency::Xp, &levels_all(99), &[], &lines(&[("fishing", 0.5)])).unwrap();
    assert_eq!((climb.skill.as_str(), climb.ticks_per_progress), ("fishing", 0.5));
    assert!((climb.rate() - 2.0).abs() < 1e-9);
    assert!(direct_climb(Currency::Levels, &levels_all(99), &[], &lines(&[])).is_none());
}

#[test]
fn coins_buy_levels_in_the_best_market_line_within_their_budget() {
    let few = buy(Currency::Levels, 10_000.0, &levels_all(40), &buy_lines(1.0, 1.0)).unwrap();
    let many = buy(Currency::Levels, 1_000_000.0, &levels_all(40), &buy_lines(1.0, 1.0)).unwrap();
    assert!(few.progress >= 1.0 && few.progress < many.progress);
    assert!(few.cost <= 10_000.0 && many.cost <= 1_000_000.0);
    // Never past 99: firemaking 40 -> 99 is 59 levels at most.
    let all = buy(Currency::Levels, 1e12, &levels_all(40), &buy_lines(1.0, 1.0)).unwrap();
    assert_eq!(all.progress, 59.0);
    assert!(buy(Currency::Levels, 0.0, &levels_all(40), &buy_lines(1.0, 1.0)).is_none());
}

fn lot(net_coins: f64, ticks: f64) -> Lot {
    Lot { net_coins, ticks, train: Vec::new(), repeats: 1.0 }
}

#[test]
fn a_one_coin_a_tick_lot_loses_to_the_direct_climb_a_very_lucrative_one_wins() {
    let level_of = levels_all(45);
    let direct = lines(&[]);
    let buying = buy_lines(2.0, 0.5);
    let climb = direct_climb(Currency::Levels, &level_of, &[], &direct).unwrap();
    // 900 coins in 900 ticks (1 coin a tick), like the air runes.
    let poor = lot_worth(Currency::Levels, &lot(900.0, 900.0), &level_of, &direct, &buying).unwrap();
    assert!(poor.rate() < climb.rate(), "{} vs {}", poor.rate(), climb.rate());
    // 200 000 coins in 3000 ticks buy fifteen levels at once.
    let rich = lot_worth(Currency::Levels, &lot(200_000.0, 3000.0), &level_of, &direct, &buying).unwrap();
    assert!(rich.rate() > climb.rate(), "{} vs {}", rich.rate(), climb.rate());
    assert_eq!(best_rate(&[climb.rate(), poor.rate(), rich.rate()]), Some(2));
    assert_eq!(best_rate(&[climb.rate(), poor.rate()]), Some(0));
}

#[test]
fn a_toward_plan_counts_its_training_as_levels_and_its_coins_over_every_repeat() {
    let level_of = levels_all(50);
    // Smithing trains fast, every other skill slowly; coins buy fast.
    let direct = lines(&[("smithing", 2.0), ("mining", 10.0)]);
    let direct = move |skill: &str, level: u8| direct(skill, level).map(|line| if skill == "smithing" { line } else { Line { ticks_per_xp: 10.0, ..line } });
    let buying = buy_lines(1.0, 0.02);
    let climb = direct_climb(Currency::Levels, &level_of, &[], &direct).unwrap();
    assert_eq!(climb.skill, "smithing");
    let toward = Lot { net_coins: 600_000.0, ticks: 600.0, train: vec![("smithing".to_string(), 50, 66)], repeats: 4.0 };
    let high = lot_worth(Currency::Levels, &toward, &level_of, &direct, &buying).unwrap();
    assert!(high.progress > 16.0, "16 trained levels plus what the coins buy");
    assert!(high.rate() > climb.rate(), "{} vs {}", high.rate(), climb.rate());
    // Bids fall: the same plan with dust coins is its training plus lots that earn nothing.
    let dust = lot_worth(Currency::Levels, &Lot { net_coins: 2_000.0, ..toward }, &level_of, &direct, &buying).unwrap();
    assert!(dust.rate() < climb.rate(), "{} vs {}", dust.rate(), climb.rate());
}

#[test]
fn a_missing_training_line_cannot_be_weighed() {
    let none = |_: &str, _: u8| None;
    let toward = Lot { net_coins: 1.0, ticks: 1.0, train: vec![("smithing".to_string(), 70, 71)], repeats: 1.0 };
    assert!(lot_worth(Currency::Levels, &toward, &levels_all(70), &none, &none).is_none());
}

#[test]
fn at_all_99_xp_per_tick_decides_and_coins_buy_xp() {
    let level_of = levels_all(99);
    let direct = lines(&[("fishing", 2.0)]);
    let buying = |skill: &str, _: u8| (skill == "firemaking").then_some(Line { coins_per_xp: 1.0, ticks_per_xp: 0.1 });
    let climb = direct_climb(Currency::Xp, &level_of, &[], &direct).unwrap();
    assert!((climb.rate() - 0.5).abs() < 1e-9);
    // 10 000 coins in 100 ticks buys 10 000 xp in 1000 ticks: 10 xp/tick vs 0.5.
    let worth = lot_worth(Currency::Xp, &lot(10_000.0, 100.0), &level_of, &direct, &buying).unwrap();
    assert!(worth.rate() > climb.rate());
    // A dust lot loses.
    let dust = lot_worth(Currency::Xp, &lot(1.0, 100.0), &level_of, &direct, &buying).unwrap();
    assert!(dust.rate() < climb.rate());
    assert!(spend_worth(Currency::Xp, 99, 99, 1.0).is_none());
}

#[test]
fn the_money_tag_of_the_current_goal_is_read_from_the_history() {
    let entry = |outcome: &str| crate::model::HistoryEntry { node: "goal".to_string(), started: 0, ended: 0, outcome: outcome.to_string() };
    let mut history = vec![entry("next:produce 1 rune_axe (bid:rune_axe)"), entry(&format!("{TOWARD_TAG}rune_axe"))];
    assert_eq!(current_money_item(&history), Some((true, "rune_axe".to_string())));
    history.push(entry(&format!("{ABANDON_TAG}rune_axe")));
    assert_eq!(current_money_item(&history), None);
    history.push(entry("next:smithing 80 (overall:climb)"));
    assert_eq!(current_money_item(&history), None);
}

#![forbid(unsafe_code)]
//! The runes of one debuff load, part of every bot's standing kit (user
//! 2026-11-25: curses complete the combat, `scripts::kit::foe_curse`).
//! Most fights are not foreseen by the work plan (fillers on men, ladder
//! rungs, loot runs), so the load is not tied to a fight slice: every bot
//! whose magic opens a debuff (3) keeps one, bought ahead by the stock
//! pass (`brain_stock`, shop first; never a blocking node: a fight
//! without runes goes on without curses) and withheld from the surplus
//! seller (`brain_sales`), one load only, what is held above it stays
//! sellable. A magic run never casts it, but the same bot fights melee
//! or ranged in its fillers, so it keeps the load too.

use lifescape_planner::stock_target::{StockLine, StockView};

/// Units per rune of one load when `magic` opens a debuff; empty below.
pub fn load_units(magic: i64) -> Vec<(String, i64)> {
    lifescape_scripts::kit::foe_curse::load_runes(magic)
}

/// Stock lines of the debuff runes (the whole load, whatever the bot's
/// market affinity: runes are not made, only bought), minus the objects
/// `skip` (another motive's bid).
pub fn stock_lines(magic: i64, view: &StockView, skip: &dyn Fn(&str) -> bool) -> Vec<StockLine> {
    let needs: Vec<(String, f64)> = load_units(magic).into_iter().filter(|(rune, _)| !skip(rune)).map(|(rune, units)| (rune, units as f64)).collect();
    lifescape_planner::stock_target::stock_plan(&needs, &StockView { held: view.held, resting: view.resting, ceiling_of: view.ceiling_of, market_affinity: 1.0, budget: view.budget })
}

/// Units the surplus seller must keep, merged into `reserved`
/// (`withhold_reserved` reads the first entry of a name: a rune already
/// reserved keeps the larger quantity).
pub fn reserve(live: &lifescape_json::Value, reserved: &mut Vec<(String, i64)>) {
    let levels = crate::brain_market::live_levels(live);
    let level_of = |skill: &str| levels.iter().find(|(name, _)| name == skill).map(|(_, level)| *level).unwrap_or(1);
    for (rune, units) in load_units(i64::from(level_of("magic"))) {
        match reserved.iter_mut().find(|(name, _)| *name == rune) {
            Some(row) => row.1 = row.1.max(units),
            None => reserved.push((rune, units)),
        }
    }
}

#[cfg(test)]
#[path = "brain_debuff_runes_tests.rs"]
mod tests;

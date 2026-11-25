//! Ticks one unit of a leg's input costs the bot (the grind of buying it
//! or the time of making it itself, whichever is shorter).
//!
//! Live 2026-11-25, paul_rhodes (coins 0): an obtain of 889 iron bars
//! resolved to `ground:iron_bar` (~13 bars per 6000 ticks, 28 legs, 185 000
//! ticks) over `smelt:iron_bar`, because the smelt's input (iron ore) was
//! priced only as a purchase at the bot's own coin rate (a poor bot: a huge
//! grind), while the bot mines that ore (1 500 mining reports). A leg's
//! input costs what is cheaper: buying it or working it (its gather or
//! drop leg at the bot's level, at the measured rate).

use lifescape_json::Value;

/// Cheaper of the purchase grind (`buy_ticks`) and the ticks of working
/// the input itself, from the yields per 6000 ticks of the ways the bot
/// can work now (a zero or negative yield is no way).
pub(crate) fn cheaper_input_ticks(buy_ticks: f64, make_yields: &[f64]) -> f64 {
    make_yields.iter().filter(|rate| **rate > 0.0).map(|rate| 6000.0 / rate).fold(buy_ticks, f64::min)
}

/// Yields per 6000 ticks of the input's own gather or drop legs (no
/// inputs of their own) the bot's level opens.
pub(crate) fn make_yields(snapshot: &crate::rates_service::Snapshot, input: &str, live: &Value) -> Vec<f64> {
    let display = crate::rates_names::display_of(input);
    lifescape_planner::obtain_legs::production_legs(input)
        .into_iter()
        .filter(|leg| leg.inputs.is_empty() && !leg.method.starts_with("ground:"))
        .filter(|leg| leg.skill.as_ref().is_none_or(|(skill, needed)| i64::from(crate::brain_succession::live_level(live, skill)) >= *needed))
        .filter_map(|leg| crate::brain_plan::farm_yield(snapshot, &leg.method, &display, live).ok())
        .collect()
}

#[cfg(test)]
#[path = "brain_input_make_tests.rs"]
mod tests;

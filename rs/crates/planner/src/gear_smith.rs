//! Smithing as a way to get the weapon the ranking picked (user
//! 2026-11-26: weapons achetés et portés, ou forgés). The buy plan
//! wants the piece the combat model ranks first; when the bot's own
//! smithing level opens a smithing way for it, the bars it makes it
//! from are weighed against the market: the piece costs the missing
//! bars at their expected price, and the brain files the obtain step
//! itself (the obtain graph smelts or buys the bars, walks to the anvil)
//! instead of waiting for a seller. Pure: levels, holdings and prices
//! come in as arguments.

use lifescape_gamedata::obtain::{ways, WayKind};

/// A smithing way the bot can run at its level.
#[derive(Debug, Clone, PartialEq)]
pub struct SmithWay {
    pub level: i64,
    /// Bars (and other inputs) the anvil consumes, with counts.
    pub inputs: Vec<(String, i64)>,
    /// Coins of the inputs the bot does not hold.
    pub cost: i64,
}

/// The cheapest smithing way of `item` at `smithing` level: inputs
/// counted at `price_of` for what `held` does not cover. `None`: no
/// smithing way, or the level is short.
pub fn smith_way(item: &str, smithing: i64, held: &dyn Fn(&str) -> i64, price_of: &dyn Fn(&str) -> i64) -> Option<SmithWay> {
    ways(item)
        .into_iter()
        .filter(|way| way.kind == WayKind::Make && way.quest.is_none())
        .filter_map(|way| {
            let (skill, level) = way.skill.clone()?;
            if skill != "smithing" || level > smithing {
                return None;
            }
            let cost = way.inputs.iter().map(|(name, count)| (count - held(name)).max(0) * price_of(name).max(1)).sum();
            Some(SmithWay { level, inputs: way.inputs.clone(), cost })
        })
        .min_by_key(|way| way.cost)
}

/// True when the bot should smith `item` itself: a way is open at its
/// level and it costs less than the resting ask (or nobody sells it).
pub fn smith_beats_buy(item: &str, smithing: i64, best_ask: Option<i64>, held: &dyn Fn(&str) -> i64, price_of: &dyn Fn(&str) -> i64) -> bool {
    smith_way(item, smithing, held, price_of).is_some_and(|way| best_ask.is_none_or(|ask| way.cost < ask))
}

/// The expected price of `item` for the budget: the market's, or what
/// smithing it costs when that is less (weighed against buying).
pub fn weighed_price(item: &str, smithing: i64, market: i64, held: &dyn Fn(&str) -> i64, price_of: &dyn Fn(&str) -> i64) -> i64 {
    smith_way(item, smithing, held, price_of).map_or(market, |way| market.min(way.cost.max(1)))
}

#[cfg(test)]
#[path = "gear_smith_tests.rs"]
mod tests;

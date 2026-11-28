#![forbid(unsafe_code)]
//! Floor of a resting ask under the decay rule (user 2026-11-28, « vente
//! à perte pour tout »): the seller's floor drops 10 % per horizon that
//! ends without an own sale, down to 1 coin; a sale lifts it back one
//! notch, never over the own cost (`QuoteBounds::own_floor`).
//!
//! - `QuoteBounds::settle_floor` is the pure step of one repricing round;
//! - a cancelled ask leaves its decayed floor in `Engine::floor_memory`
//!   (key: account and book object); the next listing of that account on
//!   that object (a regroup, a merge, a release for a quest) inherits it
//!   (`inherit`), so a relist never resets the decay; an own sale of the
//!   object clears it (`forget`): a sale proved the price, the next
//!   listing starts from the own cost again.

use lifescape_market::discovery;

use crate::market_reprice::QuoteBounds;
use crate::market_service::MarketService;

/// A remembered decayed floor is lost after this many wall seconds
/// without a relisting.
pub const MEMORY_SECS: f64 = 7_200.0;

/// Decayed floor of a cancelled ask, waiting for its replacement.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FloorMemory {
    pub floor: i64,
    pub since_wall: f64,
    pub recorded_wall: f64,
}

impl QuoteBounds {
    /// One round's floor update of a SELL (pure): an own fill lifts the
    /// floor one notch and restarts the horizon clock; otherwise every
    /// whole horizon (`horizon_ticks` x `tick_ms`) elapsed since the floor
    /// was set lowers it one notch (a late round applies all it missed).
    /// Returns true when the floor changed. Bids are never concerned.
    pub fn settle_floor(&mut self, filled: bool, wall: f64, tick_ms: f64) -> bool {
        if !self.sell {
            return false;
        }
        let before = self.floor;
        if filled {
            self.floor = discovery::floor_lifted(self.floor, self.own_floor);
            self.floor_since_wall = wall;
        } else {
            let horizon_secs = self.horizon_ticks as f64 * tick_ms.max(1.0) / 1000.0;
            let notches = discovery::horizons_elapsed(wall - self.floor_since_wall, horizon_secs);
            if notches > 0 {
                self.floor = discovery::decayed_floor(self.floor, notches);
                self.floor_since_wall += notches as f64 * horizon_secs;
            }
        }
        self.floor != before
    }

    /// True when the floor sits under the own cost (a decayed ask).
    pub fn decayed(&self) -> bool {
        self.sell && self.floor < self.own_floor
    }
}

/// Keeps the decayed floor of an ask that leaves the book (cancel).
pub fn remember(service: &MarketService, order: i64, filled_since: bool, wall: f64, tick_ms: f64) {
    let mut engine = service.lock_engine();
    let Some(mut bounds) = engine.quote_bounds.get(&order).cloned() else { return };
    if !bounds.sell {
        return;
    }
    bounds.settle_floor(filled_since, wall, tick_ms);
    if bounds.decayed() {
        engine.floor_memory.insert((bounds.account.clone(), bounds.item), FloorMemory { floor: bounds.floor, since_wall: bounds.floor_since_wall, recorded_wall: wall });
    }
}

/// A new listing of the account on the object continues the decay of the
/// ask it replaces: its floor is the LOWER of its own cost and the
/// remembered one. Returns the floor to keep with the order when changed.
pub fn inherit(service: &MarketService, bounds: &mut QuoteBounds, wall: f64) -> Option<i64> {
    if !bounds.sell {
        return None;
    }
    let mut engine = service.lock_engine();
    let memory = engine.floor_memory.remove(&(bounds.account.clone(), bounds.item))?;
    if wall - memory.recorded_wall > MEMORY_SECS || memory.floor >= bounds.floor {
        return None;
    }
    bounds.floor = memory.floor;
    bounds.floor_since_wall = memory.since_wall;
    Some(bounds.floor)
}

/// An own sale of the object: the next listing starts from the own cost.
pub fn forget(engine: &mut crate::market_service::Engine, account: &str, item: i64) {
    engine.floor_memory.remove(&(account.to_string(), item));
}

#[cfg(test)]
#[path = "market_floor_tests.rs"]
mod tests;

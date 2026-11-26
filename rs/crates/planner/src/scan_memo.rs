#![forbid(unsafe_code)]
//! Per-scan memo of the bid pricing (CPU 2026-11-25).
//!
//! `bid_response::cost_at` (the unit cost of an object, buy or make, its
//! inputs recursively) and `training_rows` (the cheapest training of a
//! skill) are pure functions of their arguments, the market and the bot.
//! A whole-market scan (`ranked_opportunities`: 140 lots a bot, a
//! `wait_answer` every minute per waiting bot, 500 ms) asks the same
//! objects again for every lot and every training method (one
//! `cost_at` of an input = 250 us, 51 methods per smithing level span).
//! Inside ONE scan the market closure and the producer never change, so
//! the first answer is the answer: the scope below keeps them on the
//! calling thread and drops them when the scan ends. Outside a scope
//! nothing is cached.

use std::cell::RefCell;
use std::collections::HashMap;

use crate::bid_response::{TrainingRow, UnitCost};
use crate::market_value::LegSite;

/// `cost_at` key: object, units, depth, training counts, output site.
pub(crate) type CostKey = (String, i64, u8, bool, (i64, i64, i64));

#[derive(Default)]
struct Memo {
    rows: HashMap<(String, u8, u8), Option<TrainingRow>>,
    costs: HashMap<CostKey, Option<UnitCost>>,
    sites: HashMap<(String, (i64, i64, i64)), Option<LegSite>>,
    /// (hits, misses) of `cost_at`, read by the tests and the bench.
    stats: (u64, u64),
}

thread_local! {
    static SCOPE: RefCell<Option<Memo>> = const { RefCell::new(None) };
}

/// Runs `scan` with a memo open (an inner scope joins the outer one).
pub fn scoped<R>(scan: impl FnOnce() -> R) -> R {
    struct Close(bool);
    impl Drop for Close {
        fn drop(&mut self) {
            if self.0 {
                SCOPE.with(|slot| *slot.borrow_mut() = None);
            }
        }
    }
    let opened = SCOPE.with(|slot| {
        let mut slot = slot.borrow_mut();
        let fresh = slot.is_none();
        if fresh {
            *slot = Some(Memo::default());
        }
        fresh
    });
    let _close = Close(opened);
    scan()
}

/// The priced skill, from the open scope's memo or from `price`.
pub(crate) fn row(skill: &str, from: u8, to: u8, price: impl FnOnce() -> Option<TrainingRow>) -> Option<TrainingRow> {
    let key = (skill.to_string(), from, to);
    let known = SCOPE.with(|slot| slot.borrow().as_ref().map(|memo| memo.rows.get(&key).cloned()));
    match known {
        Some(Some(found)) => found,
        Some(None) => {
            let found = price();
            SCOPE.with(|slot| {
                if let Some(memo) = slot.borrow_mut().as_mut() {
                    memo.rows.insert(key, found.clone());
                }
            });
            found
        }
        None => price(),
    }
}

/// The leg site of (`method`, output site), from the open scope's memo or
/// from `pick` (one bot, one seat list, one cooldown set per scan).
pub(crate) fn site(method: &str, dest: (i64, i64, i64), pick: impl FnOnce() -> Option<LegSite>) -> Option<LegSite> {
    let key = (method.to_string(), dest);
    let known = SCOPE.with(|slot| slot.borrow().as_ref().map(|memo| memo.sites.get(&key).copied()));
    match known {
        Some(Some(found)) => found,
        Some(None) => {
            let found = pick();
            SCOPE.with(|slot| {
                if let Some(memo) = slot.borrow_mut().as_mut() {
                    memo.sites.insert(key, found);
                }
            });
            found
        }
        None => pick(),
    }
}

/// (hits, misses) of the open scope's `cost` lookups (tests).
pub(crate) fn cost_stats() -> (u64, u64) {
    SCOPE.with(|slot| slot.borrow().as_ref().map_or((0, 0), |memo| memo.stats))
}

/// The unit cost of `key`, from the open scope's memo or from `price`.
pub(crate) fn cost(key: CostKey, price: impl FnOnce() -> Option<UnitCost>) -> Option<UnitCost> {
    let known = SCOPE.with(|slot| {
        slot.borrow_mut().as_mut().map(|memo| {
            let found = memo.costs.get(&key).cloned();
            memo.stats.0 += u64::from(found.is_some());
            memo.stats.1 += u64::from(found.is_none());
            found
        })
    });
    match known {
        Some(Some(found)) => found,
        Some(None) => {
            let found = price();
            SCOPE.with(|slot| {
                if let Some(memo) = slot.borrow_mut().as_mut() {
                    memo.costs.insert(key, found.clone());
                }
            });
            found
        }
        None => price(),
    }
}

#[cfg(test)]
#[path = "scan_memo_tests.rs"]
mod tests;

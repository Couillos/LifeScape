#![forbid(unsafe_code)]
//! Shop first for a stock line (user 2026-11-26: "boutique puis marché",
//! no price band). A stock object an NPC shop sells (Aubury's earth runes
//! at 4 against 13-20 on the market) is bought at the shop by an errand:
//! a free-standing `obtain_items` node (`shop:buy`, then `market:buy`
//! for what the shop could not sell), filed like the kit's purchases but
//! with no dependent, so the work never waits on it. While it is open the
//! stock pass places no market bid for the object; once it is done (or
//! died, `RETRY_SECS` later it may be filed again) the remainder goes to
//! the market bid at the market's price. No reservation between bots.

use lifescape_planner::{Alternative, Life, Node, NodeKind};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// Wall seconds before the same object is sent to the shop again.
pub const RETRY_SECS: f64 = 3600.0;

/// A shop errand to file: `qty` units of `item`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShopLeg {
    pub item: String,
    pub qty: i64,
}

/// Where a stock line's new bid goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    /// File a shop errand, no market bid yet.
    Shop,
    /// An obtain of the object is open: no second bid beside it.
    Wait,
    /// The market bid (no shop sells it, or the shop was tried lately).
    Market,
}

fn filed() -> &'static Mutex<HashMap<(String, String), f64>> {
    static TABLE: OnceLock<Mutex<HashMap<(String, String), f64>>> = OnceLock::new();
    TABLE.get_or_init(Default::default)
}

/// Pure routing: `shop_sells` (a keeper stocks it), `open` (an obtain of
/// it is in the graph), `cooling` (an errand was filed within `RETRY_SECS`).
pub fn decide(shop_sells: bool, open: bool, cooling: bool) -> Route {
    match (shop_sells, open, cooling) {
        (false, ..) => Route::Market,
        (true, true, _) => Route::Wait,
        (true, false, true) => Route::Market,
        (true, false, false) => Route::Shop,
    }
}

/// The route of a new stock bid on `item` (`wanted`: objects an open
/// obtain node wants).
pub fn route(account: &str, item: &str, wanted: &[String], now: f64) -> Route {
    let cooling = filed().lock().unwrap_or_else(|p| p.into_inner()).get(&(account.to_string(), item.to_string())).is_some_and(|at| now - at < RETRY_SECS);
    decide(lifescape_gamedata::obtain::merchant_price(item).is_some(), wanted.iter().any(|name| name == item), cooling)
}

/// Files the errands in `life`; true when it changed.
pub fn file(account: &str, life: &mut Life, legs: &[ShopLeg], now: f64) -> bool {
    for leg in legs {
        let id = lifescape_planner::next_id(life);
        let mut node = Node::new(&id, NodeKind::ObtainItems { item: leg.item.clone(), count: leg.qty }, Vec::new(), leg.qty);
        for method in ["shop:buy", "market:buy"] {
            node.alternatives.push(Alternative { method: method.to_string(), est_ticks: 0, est_coins: 0 });
        }
        lifescape_planner::insert_ready(life, node);
        filed().lock().unwrap_or_else(|p| p.into_inner()).insert((account.to_string(), leg.item.clone()), now);
        crate::logln!("brain {account}: stock {} {} at the shop first (errand {id}), the rest on the market", leg.qty, leg.item);
    }
    !legs.is_empty()
}

#[cfg(test)]
#[path = "brain_stock_shop_tests.rs"]
mod tests;

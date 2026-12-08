//! NPC sellers and NPC services in the producers' cost model (user
//! 2026-12-07: « les bots doivent pouvoir teindre les capes s'ils en ont
//! envie ou si ça rapporte de la thune »; user rule « shop then market »:
//! a buyer tries the NPC shop first). `bid_response::cost_at` prices an
//! input as held, a market ask, a make leg, and now also:
//! - a shop purchase (`shop_cost`): the server price of the cheapest
//!   keeper window the bot may use (quest-point door, opener quest, F2P
//!   zone, safe for its combat level), one walk from the shop to where the
//!   input is used;
//! - a dialogue purchase (`dialogue_cost`): `dialogue_site::purchase_cost`
//!   (conversations of `per_talk` units), its seller's site, toll and
//!   boat fares.
//! Both only compete: the cheaper total wins, the market ask included; a
//! shop price is never a floor or a band for anything.
//!
//! `service_leg`: an unskilled NPC service with inputs (Aggie's dyes, the
//! tanner) is a make way with no level gate; its fee is `Way::coins`.

use crate::bid_response::{Producer, UnitCost};
use crate::market_value::{walk_ticks, VARROCK_FOUNTAIN};

/// Ticks one conversation takes (walk-up, dialogue pages, the hand-over).
pub const TALK_TICKS: f64 = 12.0;

/// True for a leg the cost model works without a skill: an NPC service
/// that turns inputs into the object for coins (`dye:`, `tan:`). Drops,
/// ground pickups and gathers without a skill stay out.
pub fn service_leg(method: &str, inputs: &[(String, i64)]) -> bool {
    !inputs.is_empty() && (method.starts_with("dye:") || method.starts_with("tan:"))
}

/// Coins one run of `method` pays its NPC (Aggie's 5, the tanner's fee).
pub fn service_fee(method: &str) -> f64 {
    crate::method_way::method_way(method).map_or(0.0, |(_, way)| way.coins.max(0) as f64)
}

/// The seller site nearest `dest` the bot may stand at: safe for its
/// combat level, behind no door but a fare. Fares of the trip from the
/// fountain (toll unless Prince Ali is done, the boat both ways).
fn seller_site(sites: &[(i64, i64, i64)], dest: (i64, i64, i64), bot: &Producer) -> Option<((i64, i64, i64), f64)> {
    sites
        .iter()
        .filter(|site| lifescape_gamedata::danger::required_combat_at(site.0, site.1, site.2) <= bot.combat)
        .filter(|site| lifescape_gamedata::access::gates_at(site.0, site.1, site.2).iter().all(lifescape_gamedata::access::fare_only))
        .map(|site| {
            let toll = if !bot.free_pass && lifescape_gamedata::toll::crossing(VARROCK_FOUNTAIN, *site) { lifescape_gamedata::toll::FARE } else { 0 };
            let boat = if lifescape_gamedata::access::behind_boat(site.0, site.1, site.2) { 2 * lifescape_gamedata::services::BOAT_FARE_GP } else { 0 };
            (*site, (toll + boat) as f64)
        })
        .min_by(|left, right| walk_ticks(left.0, dest).total_cmp(&walk_ticks(right.0, dest)))
}

/// `units` of `item` bought from an NPC shop now: the cheapest window the
/// bot opens, per-unit server price over the units, `None` when no shop
/// stocks that many or none is open to it.
pub fn shop_cost(item: &str, units: i64, bot: &Producer, dest: (i64, i64, i64)) -> Option<UnitCost> {
    if !lifescape_gamedata::obtain::merchant_buy_allowed(item) {
        return None;
    }
    let points = lifescape_gamedata::quest_requirements::quest_points_of(bot.quests_done);
    // Per shop, its ladder cheapest first; the shop that serves all the
    // units for the least wins.
    let steps: Vec<_> = lifescape_gamedata::shop_buy::purchase_steps(item, 0)
        .into_iter()
        .filter(|step| step.quest_points <= points && step.quest.as_ref().is_none_or(|quest| bot.quests_done.iter().any(|done| done == quest || format!("quest_{done}") == *quest)))
        .collect();
    let mut shops: Vec<&str> = steps.iter().map(|step| step.shop.as_str()).collect();
    shops.dedup();
    let mut best: Option<(i64, &str)> = None;
    for shop in shops {
        let mut left = units;
        let mut coins = 0;
        for step in steps.iter().filter(|step| step.shop == shop) {
            let take = left.min(step.units);
            coins += take * step.price;
            left -= take;
        }
        if left == 0 && best.is_none_or(|(known, _)| coins < known) {
            best = Some((coins, shop));
        }
    }
    let (coins, shop) = best?;
    let reach = lifescape_gamedata::obtain::shop_reach(shop)?;
    let (site, fare) = seller_site(&reach.sites, dest, bot)?;
    let mut unit = UnitCost::bare(coins as f64 / units as f64, format!("shop {item} at {shop}"));
    unit.buy_trip = walk_ticks(site, dest);
    unit.fixed_coins = fare;
    Some(unit)
}

/// `units` of `item` bought through an NPC's dialogue now (Wyson's woad):
/// the cheapest allowed seller, its conversations' ticks, its fares.
pub fn dialogue_cost(item: &str, units: i64, bot: &Producer, dest: (i64, i64, i64)) -> Option<UnitCost> {
    let mut best: Option<(i64, f64, (i64, i64, i64), f64, i64)> = None;
    for shop in lifescape_gamedata::dialogue_shops::allowed(item) {
        let Some((site, fare)) = seller_site(&lifescape_gamedata::dialogue_shops::sites(shop), dest, bot) else { continue };
        let talks = crate::dialogue_site::talks(units, shop.per_talk);
        let coins = shop.cost * talks;
        if best.is_none_or(|(known, _, _, _, _)| coins < known) {
            best = Some((coins, fare, site, walk_ticks(site, dest), talks));
        }
    }
    let (coins, fare, site, walk, talks) = best?;
    let _ = site;
    let mut unit = UnitCost::bare(coins as f64 / units as f64, format!("buy {item} from a seller"));
    unit.ticks = talks as f64 * TALK_TICKS / units as f64;
    unit.buy_trip = walk;
    unit.fixed_coins = fare;
    Some(unit)
}

#[cfg(test)]
#[path = "bid_npc_tests.rs"]
mod tests;

#![forbid(unsafe_code)]
//! Alchemy in the brain (user 2026-11-14: "pourquoi personne n'a l'idée
//! d'alch des objets ?"). Pure rules in `lifescape_planner::alchemy`;
//! this file reads the bot's own state (magic level, staff, pack and
//! bank) and the PUBLIC market (rune prices, best bids, asks):
//! - money method: the bot's best alchemy (`alch:<object>`, profit per
//!   6000 ticks) is published in the node's `method_profit` beside the
//!   gathering and coin spots, only when the cast beats selling
//!   (`publish`), its runes gated by `tools::required_tool`;
//! - draw: a stock worth alching (net ≥ `BID_MIN_PROFIT`, rate ≥ the
//!   bot's own coin rate (its measured gain per tick, D1), no margin, runes held) draws a
//!   `MakeMoney` goal of origin `alch:<object>` (`alch_goal_for`);
//! - sales: a caster never lists what alchs for more than it sells
//!   (`alch_keep`) and keeps the QUANTITY of runes its own casts will
//!   burn (`reserve_means`: casts x the spell's nature and fire runes,
//!   one staff of fire if held; the rest of its runes is ordinary
//!   surplus, user 2026-12-01). The janitor keeps the runes by name
//!   (`alch_keep_with_means`). The cast's net (`alch_floor`) is an opening anchor
//!   of a never-traded object, never a price floor (user 2026-11-18);
//! - market (`market_pass`, every `ALCH_EVERY_SECS`): nature runes for
//!   the stock to alch (market only: a combat spot drops them, D-A), and
//!   an ask under the cast's net less the bot's time is bought to alch.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use lifescape_json::Value;
use lifescape_planner::alchemy::{alch_bid_ceiling, best_alch, caster, AlchPick, Caster, FIRE_STAFF, NATURE_RUNE};
use lifescape_planner::{GoalKind, Life};

use crate::jobs::Job;

/// Prefix of an alchemy goal's origin.
pub const ALCH_PREFIX: &str = "alch:";
/// Wall seconds between two alchemy market passes for one account.
pub const ALCH_EVERY_SECS: f64 = 600.0;
/// Most units one alchemy purchase or rune bid asks for.
pub const ALCH_LOT: i64 = 100;
/// Books an alcher bids on ahead of their asks (plan prix §4).
pub const STANDING_ALCH_ITEMS: usize = 5;
/// Units of one standing alchemy bid.
pub const STANDING_ALCH_LOT: i64 = 28;

pub(crate) fn obj_id(item: &str) -> Option<i64> {
    lifescape_gamedata::objs_by_name(item).into_iter().next().map(|obj| obj.obj_id as i64)
}

/// Current price of one object (`MarketService::reference`), 1 while the
/// market is down.
fn current_price(item: &str, deps: &crate::brain_deps::BrainDeps) -> f64 {
    let (Some(service), Some(id)) = (deps.market.clone(), obj_id(item)) else { return 1.0 };
    service.reference(id).price.max(1) as f64
}

/// What selling one unit brings now: the best bid, else the current
/// price of a traded object, else nothing (no buyer, no trade).
pub(crate) fn sale_price(item: &str, deps: &crate::brain_deps::BrainDeps) -> f64 {
    let (Some(service), Some(id)) = (deps.market.clone(), obj_id(item)) else { return 0.0 };
    let bid = service.lock_engine().books.get(&id).and_then(|book| book.best().0).map(|price| crate::market_units::to_unit(id, price)).unwrap_or(0);
    let reference = service.reference(id);
    let traded = if reference.traded { reference.price } else { 0 };
    bid.max(traded).max(0) as f64
}

/// The bot as a caster (magic level, staff of fire held, runes at their
/// current market price), `None` under magic 21.
pub(crate) fn caster_for(live: &Value, deps: &crate::brain_deps::BrainDeps) -> Option<Caster> {
    let magic = crate::brain_succession::live_level(live, "magic");
    let staff = crate::brain_ambition::live_count(live, FIRE_STAFF) > 0;
    caster(magic, staff, &|item: &str| current_price(item, deps))
}

/// Free stacks of the pack and bank by debug name (coins and runes out).
fn stacks_of(live: &Value) -> Vec<(String, i64)> {
    let mut totals: HashMap<String, i64> = HashMap::new();
    for key in ["inv", "bank"] {
        for entry in live.get(key).as_arr().cloned().unwrap_or_default() {
            let Some(name) = crate::brain_plan::live_debug_name(&entry) else { continue };
            // Banknotes count as their object (live 2026-11-15
            // bb4v5d9m: 14 steel longswords bought arrive noted, the
            // training pick read them "missing" and abandoned; the
            // script alchs a note of the base name, `note_of`).
            let name = name.strip_prefix("cert_").map(str::to_string).unwrap_or(name);
            let qty = entry.get("count").as_i64().unwrap_or(1);
            if qty > 0 && name != "coins" && !name.ends_with("rune") {
                *totals.entry(name).or_insert(0) += qty;
            }
        }
    }
    let mut out: Vec<(String, i64)> = totals.into_iter().collect();
    out.sort();
    out
}

/// The bot's own free stock (pack and bank, coins and runes out, banknotes
/// as their object, its listings out) minus what it keeps (`keep`): what
/// a guide line on its own stock may transform (R7, `GuideFilter::held`).
pub(crate) fn own_stock(live: &Value, account: &str, keep: &[String], deps: &crate::brain_deps::BrainDeps) -> Vec<(String, f64)> {
    let locks = crate::brain_locks::locked_items_in(deps.market.as_deref(), account);
    stacks_of(live)
        .into_iter()
        .filter(|(name, _)| !keep.contains(name))
        .map(|(name, qty)| {
            let free = crate::brain_locks::free_count(qty, crate::brain_locks::locked_in(&locks, &name));
            (name, free as f64)
        })
        .filter(|(_, free)| *free > 0.0)
        .collect()
}

/// Stock the bot could alch: `(object, free units, what one sells for)`,
/// minus what it keeps (`keep`: its plan's inputs, its gear, its tools).
pub(crate) fn alch_stock(live: &Value, account: &str, keep: &[String], deps: &crate::brain_deps::BrainDeps) -> Vec<(String, i64, f64)> {
    let locks = crate::brain_locks::locked_items_in(deps.market.as_deref(), account);
    stacks_of(live)
        .into_iter()
        .filter(|(name, _)| !keep.contains(name))
        .map(|(name, qty)| {
            let free = crate::brain_locks::free_count(qty, crate::brain_locks::locked_in(&locks, &name));
            (name, free)
        })
        .filter(|(name, free)| *free > 0 && lifescape_planner::alchemy::alch_value(name, true).is_some())
        .map(|(name, free)| {
            let price = sale_price(&name, deps);
            (name, free, price)
        })
        .collect()
}

/// What the bot keeps out of alchemy: its plan's inputs and products,
/// its gear (best per slot and better), its graph's obtains, its tools
/// (the permanent kit and its work's, `brain_tools::kept_tools`).
pub(crate) fn kept(life: &Life, live: &Value) -> Vec<String> {
    kept_except(life, live, None)
}

/// `kept` without what the node `skip` plans (a money node reading the
/// stock it may transform: the inputs of its own candidate lines are no
/// reserve against itself, R7 recipes on stock).
pub fn kept_except(life: &Life, live: &Value, skip: Option<&str>) -> Vec<String> {
    let mut keep = crate::brain_sales::working_keep_except(life, &[], skip);
    let levels_owned = crate::brain_market::live_levels(live);
    let levels: Vec<(&str, i64)> = levels_owned.iter().map(|(name, level)| (name.as_str(), i64::from(*level))).collect();
    let quests = crate::brain_rescue::quests_done(life);
    let quests: Vec<&str> = quests.iter().map(String::as_str).collect();
    let owned: Vec<String> = stacks_of(live).into_iter().map(|(name, _)| name).collect();
    keep.extend(lifescape_planner::gear_plan::kept_gear(&levels, &quests, &owned));
    keep.extend(crate::brain_tools::kept_tools(life, &stacks_of(live), &levels));
    keep
}

/// The bot's best alchemy now (`None`: no caster, nothing beats selling).
pub(crate) fn best_for(life: &Life, live: &Value, deps: &crate::brain_deps::BrainDeps) -> Option<(Caster, AlchPick)> {
    let mage = caster_for(live, deps)?;
    let keep = kept(life, live);
    let pick = best_alch(&mage, &alch_stock(live, &life.account, &keep, deps))?;
    Some((mage, pick))
}

/// Publishes the bot's best alchemy as a money method of `ctx` (a money
/// or coin node): `alch:<object>` at its profit per 6000 ticks.
pub fn publish(ctx: &mut lifescape_planner::expand::ReadyCtx, node: &lifescape_planner::Node, life: &Life, live: &Value, deps: &crate::brain_deps::BrainDeps) {
    if !matches!(node.kind, lifescape_planner::NodeKind::MakeMoney | lifescape_planner::NodeKind::HaveCoins { .. }) {
        return;
    }
    if let Some((_, pick)) = best_for(life, live, deps) {
        ctx.method_profit.push((format!("{ALCH_PREFIX}{}", pick.item), pick.profit_per_6000));
    }
}

/// `publish` with what the bot keeps already read (`keep`: its `kept`;
/// a filler window reads it once for its alchemy and its money lines,
/// lot 3 review, CPU).
pub(crate) fn publish_keeping(ctx: &mut lifescape_planner::expand::ReadyCtx, node: &lifescape_planner::Node, life: &Life, live: &Value, keep: &[String], deps: &crate::brain_deps::BrainDeps) {
    if !matches!(node.kind, lifescape_planner::NodeKind::MakeMoney | lifescape_planner::NodeKind::HaveCoins { .. }) {
        return;
    }
    let Some(mage) = caster_for(live, deps) else { return };
    if let Some(pick) = best_alch(&mage, &alch_stock(live, &life.account, keep, deps)) {
        ctx.method_profit.push((format!("{ALCH_PREFIX}{}", pick.item), pick.profit_per_6000));
    }
}

/// Highest price a caster bids for a nature rune: its current price plus
/// half the margin of the cast it enables (never a loss on the cast).
pub(crate) fn nature_ceiling(current: f64, margin: f64) -> i64 {
    (current.max(1.0) + margin.max(0.0) / 2.0).floor() as i64
}

/// Nature runes the bot holds (pack and bank).
fn natures_held(live: &Value) -> i64 {
    crate::brain_ambition::live_count(live, NATURE_RUNE)
}

/// Coins one tick of this caster's time costs an alchemy: what its work
/// really earns per tick (`brain_d17::coin_rate`, D1), zero for the
/// alchemist (alchemy is its mission, user 2026-11-18: every cast that
/// nets coins is worth it, the best margins first).
fn time_rate(life: &Life) -> f64 {
    if lifescape_planner::is_alcher(life) {
        0.0
    } else {
        crate::brain_d17::coin_rate(&life.account)
    }
}

/// The alchemy goal of a draw: the best stock to alch, worth the bot's
/// time like a bid (`bid_response::preempts` numbers; the alchemist
/// counts no time, `time_rate`), its nature runes held for at least
/// `MIN_ALCH_CASTS`. Origin `alch:<object>`: no milestone, the ambition
/// untouched.
pub(crate) fn alch_goal_for(life: &Life, live: &Value, deps: &crate::brain_deps::BrainDeps) -> Option<(GoalKind, String)> {
    let _phase = crate::cpu_profile::phase("alch.goal_for");
    let (_, pick) = best_for(life, live, deps)?;
    let casts = pick.casts.min(natures_held(live));
    if casts < lifescape_planner::alchemy::MIN_ALCH_CASTS {
        return None;
    }
    let own_rate = time_rate(life);
    let rate = pick.profit_each / lifescape_planner::alchemy::CAST_TICKS;
    let profit = casts as f64 * (pick.profit_each - lifescape_planner::alchemy::CAST_TICKS * own_rate);
    let too_slow = !lifescape_planner::is_alcher(life) && rate < own_rate.max(lifescape_planner::market_fit::MIN_COIN_RATE);
    if too_slow || profit < lifescape_planner::bid_response::BID_MIN_PROFIT {
        return None;
    }
    crate::logln!(
        "brain {}: alchemy pays: {casts} {} at {:.0} net each ({:.1} coins/tick vs own {own_rate:.2}, {:.0} magic XP per 6000)",
        life.account,
        pick.item,
        pick.profit_each,
        rate,
        pick.xp_per_6000
    );
    Some((GoalKind::MakeMoney, format!("{ALCH_PREFIX}{}", pick.item)))
}

/// The caster and the objects it keeps for alchemy, with their free
/// units: the `alch_stock` entries whose cast nets more than selling
/// brings now. `None` under magic 21.
fn alch_kept(life: &Life, live: &Value, deps: &crate::brain_deps::BrainDeps) -> Option<(Caster, Vec<(String, i64)>)> {
    let mage = caster_for(live, deps)?;
    let keep = kept(life, live);
    let objects = alch_stock(live, &life.account, &keep, deps)
        .into_iter()
        .filter(|(item, _, price)| mage.profit(item, *price).is_some_and(|profit| profit > 0.0))
        .map(|(item, units, _)| (item, units))
        .collect();
    Some((mage, objects))
}

/// Objects a caster keeps for alchemy instead of listing them: their
/// cast nets more than selling brings now. The SELLER's set: no rune and
/// no staff by name, their quantity is `reserve_means` (user 2026-12-01).
pub fn alch_keep(life: &Life, live: &Value, deps: &crate::brain_deps::BrainDeps) -> Vec<String> {
    alch_kept(life, live, deps).map(|(_, objects)| objects.into_iter().map(|(item, _)| item).collect()).unwrap_or_default()
}

/// `alch_keep` plus the caster's runes and staff BY NAME, whatever the
/// quantity: the JANITOR's set (`cleanup_facts`). A rune stack is one
/// bank slot, so the janitor must never drop nor NPC-sell it; only the
/// market seller releases the runes above the reservation.
pub fn alch_keep_with_means(life: &Life, live: &Value, deps: &crate::brain_deps::BrainDeps) -> Vec<String> {
    let mut out = alch_keep(life, live, deps);
    if caster_for(live, deps).is_some() {
        out.extend(caster_means());
    }
    out
}

/// What every caster keeps out of the janitor's reach: the alchemy runes
/// and the staff that pays the fire.
pub(crate) fn caster_means() -> Vec<String> {
    vec![NATURE_RUNE.to_string(), lifescape_planner::alchemy::FIRE_RUNE.to_string(), FIRE_STAFF.to_string()]
}

/// Units the surplus seller must keep for the caster's own alchemy
/// (user 2026-12-01: 17 363 nature runes sat unlisted with 49 casters,
/// 8 of them never cast): the runes of the casts its alchemy stock will
/// take (the units `alch_keep` keeps, times the spell's runes per cast;
/// no fire rune with a staff of fire) and one staff if it holds one.
/// Everything held above stays sellable. Added into `reserved`: another
/// use of the same rune (a quest, the debuff load) adds up, never max.
pub fn reserve_means(life: &Life, live: &Value, deps: &crate::brain_deps::BrainDeps, reserved: &mut Vec<(String, i64)>) {
    let Some((mage, objects)) = alch_kept(life, live, deps) else { return };
    let casts: i64 = objects.iter().map(|(_, units)| *units).sum();
    let has_staff = crate::brain_ambition::live_count(live, FIRE_STAFF) > 0;
    for (rune, per_cast) in &mage.spell.runes {
        if has_staff && rune == lifescape_planner::alchemy::FIRE_RUNE {
            continue;
        }
        add_reserved(reserved, rune, casts.saturating_mul(*per_cast));
    }
    if has_staff {
        add_reserved(reserved, FIRE_STAFF, 1);
    }
}

fn add_reserved(reserved: &mut Vec<(String, i64)>, name: &str, units: i64) {
    if units <= 0 {
        return;
    }
    match reserved.iter_mut().find(|(held, _)| held == name) {
        Some(row) => row.1 = row.1.saturating_add(units),
        None => reserved.push((name.to_string(), units)),
    }
}

/// A caster's net on one cast of `item`, rounded up (`None`: no caster,
/// or the cast loses): an opening anchor, never a price floor.
pub fn alch_floor(live: &Value, item: &str, deps: &crate::brain_deps::BrainDeps) -> Option<i64> {
    let net = caster_for(live, deps)?.net(item)?;
    (net >= 1.0).then(|| net.ceil() as i64)
}

fn last_pass() -> &'static Mutex<HashMap<String, f64>> {
    static TABLE: OnceLock<Mutex<HashMap<String, f64>>> = OnceLock::new();
    TABLE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn wall_now() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|span| span.as_secs_f64()).unwrap_or(0.0)
}

/// Resting asks (other accounts', the cheapest per book) under the
/// cast's net less the bot's time, best profit per cast FIRST, strictly
/// decreasing (user rule 2026-11-15: buy the biggest margins first):
/// `(object, book id, ask, units resting, ceiling)` (a banknote book
/// bids on its own id).
fn alch_asks(mage: &Caster, account: &str, own_rate: f64, deps: &crate::brain_deps::BrainDeps) -> Vec<(String, i64, i64, i64, i64)> {
    let mut out: Vec<(String, i64, i64, i64, i64)> = alch_book(mage, account, own_rate, deps).into_iter().filter(|row| row.2 <= row.4).collect();
    rank_by_profit(&mut out);
    out
}

/// Every alchable book's cheapest other ask with the caster's ceiling:
/// `(object, book id, ask, units resting, ceiling)`, whatever the ask.
fn alch_book(mage: &Caster, account: &str, own_rate: f64, deps: &crate::brain_deps::BrainDeps) -> Vec<(String, i64, i64, i64, i64)> {
    let Some(service) = deps.market.clone() else { return Vec::new() };
    let asks: Vec<(i64, i64, i64)> = {
        let engine = service.lock_engine();
        engine
            .books
            .iter()
            .filter_map(|(item_id, book)| {
                book.orders()
                    .into_iter()
                    .filter(|order| order.side == lifescape_market::Side::Sell && order.remaining > 0 && !order.account.eq_ignore_ascii_case(account))
                    .min_by_key(|order| order.price)
                    .map(|order| (*item_id, crate::market_units::to_unit(*item_id, order.price), order.remaining))
            })
            .collect()
    };
    let mut out = Vec::new();
    for (item_id, ask, qty) in asks {
        let Some(item) = usize::try_from(item_id).ok().and_then(lifescape_gamedata::obj_by_id).and_then(|obj| obj.name).map(|name| name.strip_prefix("cert_").unwrap_or(name).to_string()) else { continue };
        let Some(ceiling) = alch_bid_ceiling(mage, &item, own_rate) else { continue };
        out.push((item, item_id, ask, qty, ceiling));
    }
    out
}

/// Objects an alcher bids on ahead (plan prix §4, user 2026-11-18): books
/// whose cheapest ask still sits over its ceiling, the dearest cast
/// first (the most coins per cast once the sellers' learned floors come
/// down to it), `STANDING_ALCH_ITEMS` at most.
fn standing_targets(book: Vec<(String, i64, i64, i64, i64)>) -> Vec<(String, i64, i64, i64, i64)> {
    let mut over: Vec<(String, i64, i64, i64, i64)> = book.into_iter().filter(|row| row.2 > row.4).collect();
    over.sort_by(|left, right| right.4.cmp(&left.4).then_with(|| left.0.cmp(&right.0)));
    over.truncate(STANDING_ALCH_ITEMS);
    over
}

/// Biggest profit per cast (`ceiling - ask`) first, then the object name
/// for a stable order.
fn rank_by_profit(asks: &mut [(String, i64, i64, i64, i64)]) {
    asks.sort_by(|left, right| (right.4 - right.2).cmp(&(left.4 - left.2)).then_with(|| left.0.cmp(&right.0)));
}

fn claims() -> &'static Mutex<HashMap<String, std::collections::BTreeSet<i64>>> {
    static TABLE: OnceLock<Mutex<HashMap<String, std::collections::BTreeSet<i64>>>> = OnceLock::new();
    TABLE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn claim(account: &str, item: i64) {
    claims().lock().unwrap_or_else(|poisoned| poisoned.into_inner()).entry(account.to_string()).or_default().insert(item);
}

/// Objects whose `stock` bids belong to this pass for `account` since the
/// daemon started (nature runes of a caster, objects bought to alch):
/// the future-stock pass (`brain_stock`, plan marché M6) shares the
/// `stock` motive and never withdraws them.
pub(crate) fn claimed(account: &str) -> std::collections::BTreeSet<i64> {
    claims().lock().unwrap_or_else(|poisoned| poisoned.into_inner()).get(account).cloned().unwrap_or_default()
}

/// One alchemy market pass for an idle, non-Iron caster: nature runes
/// for the stock it alchs, and an ask under the alch floor bought to
/// alch it. Returns the bids placed or kept.
pub(crate) fn market_pass(job: &Job, life: &Life, live: &Value, deps: &crate::brain_deps::BrainDeps) -> usize {
    if life.profile.ironman {
        return 0;
    }
    let now = wall_now();
    {
        let mut table = last_pass().lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if table.get(&job.account).is_some_and(|last| now - last < ALCH_EVERY_SECS) {
            return 0;
        }
        table.insert(job.account.clone(), now);
    }
    let Some(service) = deps.market.clone() else { return 0 };
    let Some(mage) = caster_for(live, deps) else { return 0 };
    if let Some(id) = obj_id(NATURE_RUNE) {
        claim(&job.account, id);
    }
    let own_rate = time_rate(life);
    let coins = crate::brain_gear::free_coins(job, None, deps);
    let natures = natures_held(live);
    let mut placed = 0;
    // Runes for the stock: a nature rune is worth its price plus half the
    // margin of the cast it enables.
    // The opportunity a rune serves: the bot's own stock to alch, else the
    // best ask to buy and alch (a caster with nothing in hand still buys
    // runes for the cheap lots others list, live 2026-11-15).
    let opportunity = best_for(life, live, deps).map(|(_, pick)| (pick.item, pick.casts, pick.profit_each)).or_else(|| {
        alch_asks(&mage, &job.account, own_rate, deps).into_iter().next().map(|(item, _, ask, resting, ceiling)| (item, resting.min(ALCH_LOT), (ceiling - ask) as f64))
    });
    if let (Some((item, casts, margin)), Some(id)) = (opportunity, obj_id(NATURE_RUNE)) {
        let missing = (casts.max(lifescape_planner::alchemy::MIN_ALCH_CASTS) - natures).clamp(0, ALCH_LOT);
        let ceiling = nature_ceiling(current_price(NATURE_RUNE, deps), margin);
        if missing > 0 && ceiling >= 1 && coins >= ceiling {
            let qty = missing.min(coins / ceiling.max(1));
            if let Ok(crate::market_reprice::StandingBid::Placed { price, .. }) = crate::market_reprice::keep_bid(&service, &job.account, id, qty, ceiling, crate::market_lineage::STOCK) {
                crate::logln!("brain {}: alchemy needs {qty} nature runes, bid @ {price} (ceiling {ceiling}) for {item}", job.account);
            }
            placed += 1;
        }
    }
    // Buy to alch, biggest profit per cast first and down the list while
    // runes, coins and the lot last (user rule 2026-11-15).
    if natures >= lifescape_planner::alchemy::MIN_ALCH_CASTS {
        let (mut runes_left, mut coins_left, mut lot_left) = (natures, coins, ALCH_LOT);
        for (item, id, ask, resting, ceiling) in alch_asks(&mage, &job.account, own_rate, deps) {
            let qty = resting.min(runes_left).min(lot_left).min(coins_left / ask.max(1));
            if qty < 1 {
                continue;
            }
            claim(&job.account, id);
            if let Ok(crate::market_reprice::StandingBid::Placed { price, .. }) = crate::market_reprice::keep_bid(&service, &job.account, id, qty, ceiling, crate::market_lineage::STOCK) {
                crate::logln!("brain {}: buys {qty} {item} @ {price} to alch (ask {ask}, alch floor {ceiling}, profit {} each)", job.account, ceiling - ask);
            }
            placed += 1;
            runes_left -= qty;
            lot_left -= qty;
            coins_left -= qty * ask.max(1);
            if runes_left < 1 || lot_left < 1 || coins_left < 1 {
                break;
            }
        }
    }
    // An alcher bids ahead under the asks still over its ceiling (plan
    // prix §4): a real buyer the sellers' learned floors walk down to.
    if lifescape_planner::is_alcher(life) {
        let mut coins_left = crate::brain_gear::free_coins(job, None, deps);
        for (item, id, ask, resting, ceiling) in standing_targets(alch_book(&mage, &job.account, own_rate, deps)) {
            let qty = resting.min(STANDING_ALCH_LOT).min(coins_left / ceiling.max(1));
            if qty < 1 {
                continue;
            }
            claim(&job.account, id);
            if let Ok(crate::market_reprice::StandingBid::Placed { price, .. }) = crate::market_reprice::keep_bid(&service, &job.account, id, qty, ceiling, crate::market_lineage::STOCK) {
                crate::logln!("brain {}: bids ahead {qty} {item} @ {price} to alch (ask {ask} over its ceiling {ceiling})", job.account);
            }
            placed += 1;
            coins_left -= qty * ceiling;
        }
    }
    placed
}

#[cfg(test)]
mod notes_tests {
    use lifescape_json::{object, Value};

    /// Noted and unnoted stock of one object fold into one stack.
    #[test]
    fn banknotes_fold_into_their_object() {
        let note = |name: &str, count: i64| object(vec![("name", Value::Str(name.to_string())), ("count", Value::Int(count))]);
        let live = object(vec![
            ("inv", Value::Arr(vec![note("steel_longsword", 1)])),
            ("bank", Value::Arr(vec![note("cert_steel_longsword", 13), note("naturerune", 40)])),
        ]);
        assert_eq!(super::stacks_of(&live), vec![("steel_longsword".to_string(), 14)]);
    }

    /// A caster keeps its runes and staff; a rune's ceiling is its price
    /// plus half the cast margin it enables.
    #[test]
    fn casters_keep_their_runes_and_bid_on_the_margin() {
        // The janitor still keeps the runes by name; the seller keeps only a quantity.
        let means = super::caster_means();
        assert!(means.iter().any(|name| name == "naturerune") && means.iter().any(|name| name == "firerune"));
        let spell = lifescape_planner::alchemy::alch_spell(55).expect("high alchemy at 55");
        assert!(spell.runes.iter().any(|(rune, per_cast)| rune == "naturerune" && *per_cast == 1), "one nature rune per cast");
        assert_eq!(super::nature_ceiling(1.0, 400.0), 201, "a 400-coin cast pays a nature up to 201");
        assert_eq!(super::nature_ceiling(4.0, -3.0), 4, "a losing cast never lifts the bid");
    }

    /// Plan prix §4: an alcher bids ahead on the books whose ask is still
    /// over its ceiling, the dearest cast first, five at most.
    #[test]
    fn an_alcher_bids_ahead_under_the_dearest_casts() {
        let row = |item: &str, ask: i64, ceiling: i64| (item.to_string(), 0, ask, 5, ceiling);
        let book = vec![
            row("mithril_kiteshield", 1_241, 1_205),
            row("mithril_full_helm", 838, 737),
            row("iron_platebody", 150, 221),
            row("rune_scimitar", 15_000, 14_000),
            row("steel_platelegs", 700, 590),
            row("bronze_axe", 30, 4),
            row("iron_dagger", 20, 5),
        ];
        let order: Vec<String> = super::standing_targets(book).into_iter().map(|row| row.0).collect();
        assert_eq!(order, vec!["rune_scimitar", "mithril_kiteshield", "mithril_full_helm", "steel_platelegs", "iron_dagger"], "the iron platebody ask is under its ceiling: bought, not bid ahead");
    }

    /// Buys go down the list by profit per cast, biggest first.
    #[test]
    fn alch_buys_rank_by_decreasing_profit() {
        let row = |item: &str, ask: i64, ceiling: i64| (item.to_string(), 0, ask, 5, ceiling);
        let mut asks = vec![row("steel_pickaxe", 1, 130), row("mithril_pickaxe", 2, 450), row("iron_dagger", 1, 6), row("black_battleaxe", 1, 435)];
        super::rank_by_profit(&mut asks);
        let order: Vec<&str> = asks.iter().map(|row| row.0.as_str()).collect();
        assert_eq!(order, vec!["mithril_pickaxe", "black_battleaxe", "steel_pickaxe", "iron_dagger"]);
    }
}

#[cfg(test)]
#[path = "brain_alch_reserve_tests.rs"]
mod reserve_tests;

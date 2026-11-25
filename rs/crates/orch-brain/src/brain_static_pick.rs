#![forbid(unsafe_code)]
//! The static tranche of a smithing climb when no training guide is
//! published (the first cycle after a daemon start) or none of its lines
//! reaches the bot (live 2026-11-25, nathan_t: smithing 86 -> 88, 1 326
//! iron bars in the bank, the static tranche named `smith:rune_dagger`,
//! a bid on 976 runite bars nobody sells, an hour of fillers).
//!
//! The static method is the best metal open (`training::default_smith_
//! product`), blind to what the bot holds or what anybody sells. Here it
//! is judged first: a metal whose bars the bot HOLDS comes first (the
//! previous pick again when it still works), then a metal somebody sells
//! (NPC shop, an ask, a recent trade) or the bot smelts from ore it holds
//! or can buy; the static method only when nothing else is within reach.
//! The pick is a `TrainPick` handed to the resolver like a guide's.

use lifescape_planner::training::{smith_products, SmithProduct, TrainPick, METALS};

/// Presses of one metal a stock must cover to be worked before anything
/// else (a few stray bars are no tranche).
const STOCK_PRESSES: i64 = 10;

/// The metal's rank (bronze 0 .. rune 5): XP per bar rises with it.
fn rank(bar: &str) -> usize {
    METALS.iter().position(|(name, _, _)| *name == bar).unwrap_or(0)
}

/// True when the bot makes `need` bars of `bar` from ore it holds in
/// that quantity or that someone sells (a few ores held are no tranche:
/// live nathan_t 2026-11-25, 8 runite ores against 968 wanted).
fn smeltable(bar: &str, need: i64, held: &dyn Fn(&str) -> i64, sells: &dyn Fn(&str) -> bool) -> bool {
    lifescape_gamedata::recipes::all_recipes(Some("smelt"))
        .into_iter()
        .filter(|recipe| recipe.members == Some(false))
        .filter_map(|recipe| {
            let made = recipe.outputs.iter().find(|(out, _)| out == bar).map(|(_, count)| (*count).max(1))?;
            Some((recipe, made))
        })
        .any(|(recipe, made)| {
            let batches = (need + made - 1) / made;
            recipe.inputs.iter().all(|(input, count)| held(input) >= count.max(&1) * batches || sells(input))
        })
}

/// True when the bot holds `need` bars of `bar` (a tranche), or somebody
/// sells them, or it smelts them (quantities, never one unit).
fn reachable(bar: &str, need: i64, held: &dyn Fn(&str) -> i64, sells: &dyn Fn(&str) -> bool) -> bool {
    held(bar) >= need || sells(bar) || smeltable(bar, need, held, sells)
}

/// Bars one tranche of `product`'s metal takes (`STOCK_PRESSES` presses).
fn tranche_bars(product: &SmithProduct) -> i64 {
    product.bars * STOCK_PRESSES
}

/// True when `method` is an anvil product whose bars the bot holds for
/// a tranche (`STOCK_PRESSES`).
fn on_stock(method: &str, held: &dyn Fn(&str) -> i64) -> bool {
    let product = method.strip_prefix("smith:");
    smith_products().iter().any(|row| Some(row.product.as_str()) == product && held(row.bar) >= row.bars * STOCK_PRESSES)
}

/// Best metal first, then most bars per press, then the first unlocked.
fn best(rows: Vec<&SmithProduct>) -> Option<&SmithProduct> {
    rows.into_iter().max_by(|a, b| rank(a.bar).cmp(&rank(b.bar)).then_with(|| a.bars.cmp(&b.bars)).then_with(|| b.level.cmp(&a.level)))
}

/// The pick for a smithing climb at `level` (module doc); `None`: the
/// static method stands (it is itself within reach, or nothing is).
/// `held`: free units; `sells`: a seller exists for the object;
/// `previous`: the node's last method.
pub(crate) fn smithing_pick(level: u8, held: &dyn Fn(&str) -> i64, sells: &dyn Fn(&str) -> bool, previous: Option<&str>) -> Option<TrainPick> {
    let default = lifescape_planner::training::default_smith_product(level);
    let default_bar = lifescape_planner::training::default_smith_bar(level);
    let open: Vec<_> = smith_products().iter().filter(|row| row.level <= level).collect();
    let stocked = |row: &&SmithProduct| held(row.bar) >= row.bars * STOCK_PRESSES;
    let keep = previous.and_then(|method| method.strip_prefix("smith:")).and_then(|product| open.iter().find(|row| row.product == product)).filter(|row| stocked(row));
    let chosen = keep.copied().or_else(|| best(open.iter().copied().filter(|row| stocked(row)).collect())).or_else(|| {
        // Nothing in stock: the static metal when somebody sells its
        // bars, else the best metal within reach.
        let within = |bar: &str, need: i64| reachable(bar, need, held, sells);
        if open.iter().any(|row| row.bar == default_bar && within(row.bar, tranche_bars(row))) {
            return None;
        }
        best(open.iter().copied().filter(|row| within(row.bar, tranche_bars(row))).collect())
    })?;
    if chosen.product == default && held(chosen.bar) < chosen.bars * STOCK_PRESSES {
        return None;
    }
    Some(TrainPick { method: format!("smith:{}", chosen.product), batch: 0, missing: Vec::new(), buys_inputs: false, cost_per_xp: 0.0, xp_per_tick: 0.0, profit_per_tick: 0.0 })
}

/// True when a seller of `item` exists now: an ask on the book, a recent
/// trade, or an NPC shop (never the bot's own bid).
pub(crate) fn seller_exists(item: &str, deps: &crate::brain_deps::BrainDeps) -> bool {
    if crate::market_discovery::shop_buy(item).is_some() {
        return true;
    }
    let Some(service) = deps.market.as_deref() else { return false };
    if crate::brain_tool_shop::best_ask(service, item).is_some() {
        return true;
    }
    // A trade only counts while recent: one tranche's market leg.
    let window = (crate::brain_await::AWAIT_FILL_TICKS * deps.clock.tick_ms() / 1000) as i64;
    let now = crate::market_service::MarketService::now_clock();
    service.item_id_by_name(&crate::brain_reserve::display_of(item)).and_then(|id| service.newest_fill_clock(id)).is_some_and(|clock| now - clock <= window)
}

/// Live wrapper: fills `ctx.training` with the stock-aware pick for a
/// smithing climb the guide did not serve. Returns true when it did.
pub(crate) fn fill(ctx: &mut lifescape_planner::expand::ReadyCtx, node: &lifescape_planner::Node, skill: &str, level: u8, live: &lifescape_json::Value, life: &lifescape_planner::Life, deps: &crate::brain_deps::BrainDeps) -> bool {
    if skill != "smithing" {
        return false;
    }
    let locks = crate::brain_locks::locked_items_in(deps.market.as_deref(), &life.account);
    let held = |item: &str| crate::brain_train::family_units(item, &|name: &str| crate::brain_locks::free_count(crate::brain_ambition::live_count(live, name), crate::brain_locks::locked_in(&locks, name)));
    let sells = |item: &str| seller_exists(item, deps);
    let Some(pick) = smithing_pick(level, &held, &sells, node.blocked_by.as_deref()) else { return false };
    crate::logln!("brain {}: {} smithing {level}: static tranche replaced by {} (what the bot holds or what somebody sells)", life.account, node.id, pick.method);
    ctx.training = Some(pick);
    true
}

/// Runs `body` on the bot's live views: free units held (family counted)
/// and the existence of a seller.
fn with_views<R>(life: &lifescape_planner::Life, live: &lifescape_json::Value, deps: &crate::brain_deps::BrainDeps, body: impl FnOnce(&dyn Fn(&str) -> i64, &dyn Fn(&str) -> bool) -> R) -> R {
    let locks = crate::brain_locks::locked_items_in(deps.market.as_deref(), &life.account);
    let held = |item: &str| crate::brain_train::family_units(item, &|name: &str| crate::brain_locks::free_count(crate::brain_ambition::live_count(live, name), crate::brain_locks::locked_in(&locks, name)));
    let sells = |item: &str| seller_exists(item, deps);
    body(&held, &sells)
}

/// The stock pick a smithing `climb` could train with instead of its own
/// method, when that one is another and its bars are in the bank (zero
/// input ticks: always cheaper than producing or buying an input). `None`
/// for any other skill.
pub(crate) fn climb_on_stock(life: &lifescape_planner::Life, climb: &lifescape_planner::Node, live: &lifescape_json::Value, deps: &crate::brain_deps::BrainDeps) -> Option<TrainPick> {
    if !matches!(&climb.kind, lifescape_planner::NodeKind::ReachLevel { skill, .. } if skill == "smithing") {
        return None;
    }
    let level = crate::brain_succession::live_level(live, "smithing");
    with_views(life, live, deps, |held, sells| {
        smithing_pick(level, held, sells, climb.method.as_deref()).filter(|pick| on_stock(&pick.method, held) && Some(pick.method.as_str()) != climb.method.as_deref())
    })
}

/// A persisted smithing climb method whose bars the bot neither holds nor
/// can buy, while its stock trains the same skill, is dropped on the next
/// pass (rule applies to existing state, 2026-11-25): the obtain chain
/// under it is closed and the climb picks afresh. Chains with a worker on
/// them wait for it to end. True when a climb was released.
pub(crate) fn sweep_stale(life: &mut lifescape_planner::Life, live: &lifescape_json::Value, deps: &crate::brain_deps::BrainDeps) -> bool {
    use lifescape_planner::{NodeKind, NodeStatus};
    let mut released = false;
    for position in 0..life.nodes.len() {
        let node = &life.nodes[position];
        let Some(method) = node.method.clone() else { continue };
        if !matches!(&node.kind, NodeKind::ReachLevel { skill, .. } if skill == "smithing") || matches!(node.status, NodeStatus::Done | NodeStatus::Abandoned | NodeStatus::Active) {
            continue;
        }
        let chain = lifescape_planner::below_chain(life, position, None);
        // A market leg parked on the book is no worker.
        if chain.iter().any(|at| life.nodes[*at].status == NodeStatus::Active && life.nodes[*at].method.as_deref() != Some("market:buy")) {
            continue;
        }
        let level = crate::brain_succession::live_level(live, "smithing");
        let stale = with_views(life, live, deps, |held, sells| {
            let product = method.strip_prefix("smith:").unwrap_or("");
            let row = smith_products().iter().find(|row| row.product == product);
            row.is_some_and(|row| !reachable(row.bar, tranche_bars(row), held, sells)) && smithing_pick(level, held, sells, Some(&method)).is_some_and(|pick| on_stock(&pick.method, held) && pick.method != method)
        });
        if !stale {
            continue;
        }
        for change in lifescape_planner::release_climb(life, position, &chain) {
            crate::logln!("brain {}: {change}", life.account);
        }
        crate::logln!("brain {}: smithing climb {} leaves {method} (its bars neither held nor sold), its stock trains instead", life.account, life.nodes[position].id);
        released = true;
    }
    released
}

#[cfg(test)]
#[path = "brain_static_pick_tests.rs"]
mod tests;

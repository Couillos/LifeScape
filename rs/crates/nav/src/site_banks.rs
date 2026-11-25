//! The bank serving each work site, by route cost (tour 3, point 2).
//!
//! The bank of a site was the nearest booth as the crow flies
//! (`danger::site_bank`, the spot pickers' `nearest_bank_at`): the
//! Lumbridge swamp mine banked at Al Kharid, 27 tiles away on the map and
//! 467 walked around the river (Draynor: 170). Every site of the
//! catalogue now reads its bank from `gamedata/data/site_banks.json`,
//! computed here offline with the planner's own costs (`costs::
//! plan_costs`: doors, stairs, rides, F2P, no paid edge): the bank whose
//! route reaches the site's stand cheapest, (compute bound `bound`). One search
//! per bank prices every site at once (the bank's trip both ways rides
//! the same edges; a one-way edge is the only asymmetry). The golden test
//! (`tests/site_banks.rs`) recomputes the table so it never drifts from
//! the collision.
//!
//! No distance refusal (user 2026-11-24): a site is served by the
//! cheapest bank route however long (the Wilderness runite, 390 tiles).
//! `bound` is only a compute bound on the route cost, far above any real
//! F2P route; and no Chebyshev pre-filter, which a ladder defeats (the
//! Dwarven Mine lies 6400 rows from its bank on the map and a few
//! hundred tiles away on foot). Each route also reports the highest
//! danger met on its way (`RouteRisk`).

#![forbid(unsafe_code)]

use crate::collision::tile_walkable;
use crate::plan::{prepare_shared, NavOptions, Tile};
use crate::static_world::StaticWorld;
use crate::tables::Tables;

/// The bank serving one site: index into the bank list and route cost.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Served {
    pub bank: usize,
    pub cost: u32,
    /// Highest `RouteRisk` value met on that route (0: none painted).
    pub risk: u8,
}

/// Where a route to `site` ends: the site itself when walkable and open,
/// else its nearest walkable tile within two tiles (a rock, a tree, a
/// fishing spot on the water, a counter) that is no sealed pocket (a tile
/// boxed in by the rocks of its own cluster: Varrock east iron), `None`
/// when none is.
pub(crate) fn open_stand(world: &StaticWorld, tables: &Tables, shared: &crate::plan::SharedEdges, site: Tile) -> Option<Tile> {
    let open = |tile: Tile| match crate::pocket::verdict(world, tables, shared, tile) {
        crate::pocket::PocketVerdict::Open => true,
        crate::pocket::PocketVerdict::Closed { .. } => false,
    };
    let mut first: Option<Tile> = None;
    for tile in stand_candidates(world, site) {
        first.get_or_insert(tile);
        if open(tile) {
            return Some(tile);
        }
    }
    // Every candidate sealed: the nearest one (no route will reach it).
    first
}

/// Walkable tiles a site is reached from, nearest first: the site itself,
/// then its rings at one and two tiles (orthogonal first, fixed order).
fn stand_candidates(world: &StaticWorld, site: Tile) -> Vec<Tile> {
    let mut out: Vec<Tile> = Vec::new();
    if tile_walkable(world.get(site.x, site.z, site.level)) {
        out.push(site);
    }
    for radius in 1i32..=2 {
        let mut ring: Vec<Tile> = Vec::new();
        for dx in -radius..=radius {
            for dz in -radius..=radius {
                if dx.abs().max(dz.abs()) != radius {
                    continue;
                }
                let tile = Tile { x: site.x + dx, z: site.z + dz, level: site.level };
                if tile_walkable(world.get(tile.x, tile.z, tile.level)) {
                    ring.push(tile);
                }
            }
        }
        // Orthogonal neighbours first (a stand that works the loc), then
        // a fixed order: the table never depends on iteration order.
        ring.sort_by_key(|tile| ((tile.x - site.x).abs() + (tile.z - site.z).abs(), tile.x, tile.z));
        out.extend(ring);
    }
    out
}

/// Costs of `dests` from `from` (plain search: route cost, and the
/// danger of its route) with the lowest danger among that route and the
/// one of a search that detours around every hunter (`cautious`): what a
/// bot that avoids danger would meet. The cost is the plain one: the
/// detour penalty never enters a walk cost.
fn priced(
    world: &StaticWorld,
    tables: &Tables,
    (shared, memo, options, cautious): (&crate::plan::SharedEdges, &crate::pocket::PocketMemo, &NavOptions, &NavOptions),
    from: Tile,
    dests: &[Tile],
    cap: u32,
    risk: &crate::route_risk::RouteRisk,
) -> Vec<Option<(u32, u8)>> {
    let plain = crate::costs::plan_costs_routed(world, tables, from, dests, options, shared, Some(memo), cap, Some(risk));
    let careful = crate::costs::plan_costs_routed(world, tables, from, dests, cautious, shared, Some(memo), cap, Some(risk));
    plain.into_iter().zip(careful).map(|(plain, careful)| plain.map(|(cost, plain_risk)| (cost, careful.map_or(plain_risk, |(_, careful_risk)| careful_risk.min(plain_risk))))).collect()
}

/// One capped multi-target search per bank (in parallel) over the
/// `(site slot, stand)` targets; each slot keeps its cheapest route in
/// `out` (ties: the lower bank index). False when a search panicked.
fn inbound(
    world: &StaticWorld,
    tables: &Tables,
    (shared, memo, options, cautious): (&crate::plan::SharedEdges, &crate::pocket::PocketMemo, &NavOptions, &NavOptions),
    banks: &[Tile],
    targets: &[(usize, Tile)],
    bound: i32,
    risk: &crate::route_risk::RouteRisk,
    out: &mut [Option<Served>],
) -> bool {
    let cap = bound.max(0) as u32;
    let mut complete = true;
    std::thread::scope(|scope| {
        let workers: Vec<_> = banks
            .iter()
            .enumerate()
            .map(|(index, bank)| {
                scope.spawn(move || {
                    let dests: Vec<Tile> = targets.iter().map(|(_, tile)| *tile).collect();
                    let costs = priced(world, tables, (shared, memo, options, cautious), *bank, &dests, cap, risk);
                    (index, targets.iter().map(|(slot, _)| *slot).zip(costs).collect::<Vec<_>>())
                })
            })
            .collect();
        for worker in workers {
            let Ok((index, priced)) = worker.join() else {
                complete = false;
                continue;
            };
            for (slot, cost) in priced {
                let Some((cost, risk)) = cost else { continue };
                if out[slot].is_none_or(|known| (cost, index) < (known.cost, known.bank)) {
                    out[slot] = Some(Served { bank: index, cost, risk });
                }
            }
        }
    });
    complete
}

/// Cheapest bank of `banks` (their stand tiles) for every site of
/// `sites`: one capped multi-target search per bank (`bound`: a compute bound
/// on the route cost, never a refusal), the cheapest route wins (ties:
/// the lower bank index). `None` where no bank route reaches the site; `None` overall when the
/// edge set cannot be prepared. Banks are searched in parallel.
pub fn serving_banks(world: &StaticWorld, tables: &Tables, sites: &[Tile], banks: &[Tile], risk: &crate::route_risk::RouteRisk, bound: i32) -> Option<Vec<Option<Served>>> {
    let options = NavOptions { f2p_only: true, ..NavOptions::default() };
    let cautious = NavOptions { danger: risk.zones(), ..options.clone() };
    let shared = prepare_shared(world, tables, &options, &mut || true)?;
    // Pocket verdicts of the stands, flooded once for every bank.
    let memo = crate::pocket::PocketMemo::default();
    let stands: Vec<Option<Tile>> = sites.iter().map(|site| open_stand(world, tables, &shared, *site)).collect();
    let cap = bound.max(0) as u32;
    let mut out: Vec<Option<Served>> = vec![None; sites.len()];
    // Inbound from every bank: each site's open stand first; a site still
    // unserved then tries every other tile it is reached from (the ladder
    // hut of the Mining Guild: its first open tile is walled off).
    let first: Vec<(usize, Tile)> = stands.iter().enumerate().filter_map(|(slot, stand)| stand.map(|tile| (slot, tile))).collect();
    let mut complete = inbound(world, tables, (&shared, &memo, &options, &cautious), banks, &first, bound, risk, &mut out);
    let mut others: Vec<(usize, Tile)> = Vec::new();
    for (slot, site) in sites.iter().enumerate().filter(|(slot, _)| out[*slot].is_none()) {
        others.extend(stand_candidates(world, *site).into_iter().filter(|tile| Some(*tile) != stands[slot]).map(|tile| (slot, tile)));
    }
    complete &= inbound(world, tables, (&shared, &memo, &options, &cautious), banks, &others, bound, risk, &mut out);
    if !complete {
        return None;
    }
    // A site no bank reaches inbound (a guild door the bank side cannot
    // open, a one-way door) is priced outbound: the bot already works
    // there and walks out to bank (live: the crafting guild's pottery
    // oven, 134 tiles to Falador east outbound, no route inbound).
    let missing: Vec<(usize, Tile)> = stands
        .iter()
        .enumerate()
        .filter(|(slot, stand)| out[*slot].is_none() && stand.is_some())
        .filter_map(|(slot, stand)| stand.map(|tile| (slot, tile)))
        .collect();
    let threads = std::thread::available_parallelism().map(|count| count.get()).unwrap_or(4).max(1);
    std::thread::scope(|scope| {
        let (shared, memo, options, cautious, missing) = (&shared, &memo, &options, &cautious, &missing);
        let workers: Vec<_> = (0..threads)
            .map(|worker| {
                scope.spawn(move || {
                    let mut found: Vec<(usize, Served)> = Vec::new();
                    for (slot, stand) in missing.iter().skip(worker).step_by(threads) {
                        let costs = priced(world, tables, (shared, memo, options, cautious), *stand, banks, cap, risk);
                        let best = costs.into_iter().enumerate().filter_map(|(index, priced)| priced.map(|(cost, risk)| Served { bank: index, cost, risk })).min_by_key(|served| (served.cost, served.bank));
                        if let Some(best) = best {
                            found.push((*slot, best));
                        }
                    }
                    found
                })
            })
            .collect();
        for worker in workers {
            match worker.join() {
                Ok(found) => {
                    for (slot, served) in found {
                        out[slot] = Some(served);
                    }
                }
                Err(_) => complete = false,
            }
        }
    });
    complete.then_some(out)
}

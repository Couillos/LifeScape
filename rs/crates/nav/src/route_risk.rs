#![forbid(unsafe_code)]
//! Highest danger met along a route (user 2026-11-24: a far site is
//! priced on its whole walk, not only on its two ends).
//!
//! The nav crate knows no game data: the offline dumper
//! (`tests/site_banks.rs`) paints the squares of the aggressive NPCs
//! (`gamedata::danger::hunters`, each with the combat level from which it
//! turns harmless) into a `RouteRisk`; `costs::plan_costs_routed` carries
//! the maximum of the painted values along the cheapest route of every
//! target. Data-driven and offline: the planner never searches a route.

use std::collections::HashMap;

use crate::plan::Tile;

/// Combat level required per tile, painted from danger squares.
#[derive(Debug, Default, Clone)]
pub struct RouteRisk {
    squares: HashMap<(i32, i32, i32), u8>,
    zones: Vec<crate::plan::DangerZone>,
}

impl RouteRisk {
    pub fn new() -> RouteRisk {
        RouteRisk::default()
    }

    /// Paints the Chebyshev square of `radius` around (`x`, `z`) on
    /// `level` with `required`; a tile keeps the highest value painted.
    pub fn paint(&mut self, x: i32, z: i32, level: i32, radius: i32, required: u8) {
        self.zones.push(crate::plan::DangerZone { x, z, level, radius });
        for tile_x in x - radius..=x + radius {
            for tile_z in z - radius..=z + radius {
                let slot = self.squares.entry((tile_x, tile_z, level)).or_insert(0);
                *slot = (*slot).max(required);
            }
        }
    }

    /// Value painted on a tile (0 when none).
    pub fn at(&self, tile: Tile) -> u8 {
        self.squares.get(&(tile.x, tile.z, tile.level)).copied().unwrap_or(0)
    }

    /// The painted squares as nav danger zones: a route priced with them
    /// detours around every hunter that costs less than walking through
    /// (what the live walker does), so its recorded risk is the one a
    /// bot actually meets, not that of the straightest line.
    pub fn zones(&self) -> Vec<crate::plan::DangerZone> {
        self.zones.clone()
    }

    pub fn is_empty(&self) -> bool {
        self.squares.is_empty()
    }
}

/// Tiles around a route's start (the bank, for an inbound search) whose
/// danger belongs to the endpoint, not to the walk: `danger::
/// site_requirement` reads the booth itself, and a hunter whose square
/// reaches the bank's doorstep (Draynor's jail guards, radius 17) would
/// otherwise raise every site that banks there.
pub const START_MARGIN: i32 = 20;

/// Maximum of the painted values along the cheapest route to every state
/// the search has relaxed (closed and door-opened states apart, like the
/// distances).
pub(crate) struct RiskTrack<'a> {
    table: Option<&'a RouteRisk>,
    start: Option<Tile>,
    /// Per state: (danger met before the tile, danger met through it).
    closed: crate::plan::U64Map<(u8, u8)>,
    opened: crate::plan::U64Map<(u8, u8)>,
}

impl<'a> RiskTrack<'a> {
    pub(crate) fn new(table: Option<&'a RouteRisk>) -> RiskTrack<'a> {
        RiskTrack { table, start: None, closed: Default::default(), opened: Default::default() }
    }

    /// The start tile carries nothing: its own square is read at its
    /// end (the booth or the site), not on the walk.
    pub(crate) fn seed(&mut self, tile: Tile) {
        if self.table.is_some() {
            self.start = Some(tile);
            self.closed.insert(tile.key(), (0, 0));
        }
    }

    /// Danger met through the state popped at `tile` (its own included).
    pub(crate) fn get(&self, tile: Tile, opened: bool) -> u8 {
        self.pair(tile, opened).1
    }

    /// Danger met on the way TO the state at `tile`, the tile itself left
    /// out: a target's reading, its own square being the site's or the
    /// bank's (read by `danger::site_requirement` at the booth, not at
    /// the stand a tile off).
    pub(crate) fn before(&self, tile: Tile, opened: bool) -> u8 {
        self.pair(tile, opened).0
    }

    fn pair(&self, tile: Tile, opened: bool) -> (u8, u8) {
        if self.table.is_none() {
            return (0, 0);
        }
        let map = if opened { &self.opened } else { &self.closed };
        map.get(&tile.key()).copied().unwrap_or((0, 0))
    }

    /// The state at `tile` was just improved from a state carrying
    /// `carried`: it carries the higher of that and its own tile.
    pub(crate) fn record(&mut self, tile: Tile, opened: bool, carried: u8) {
        let Some(table) = self.table else { return };
        let map = if opened { &mut self.opened } else { &mut self.closed };
        let own = if self.start.is_some_and(|start| start.level == tile.level && (start.x - tile.x).abs().max((start.z - tile.z).abs()) <= START_MARGIN) { 0 } else { table.at(tile) };
        map.insert(tile.key(), (carried, carried.max(own)));
    }
}

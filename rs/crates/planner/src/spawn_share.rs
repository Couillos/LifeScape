//! A ground spawn's output is shared (live 2026-11-22: ~10 bots on the
//! waterrune spawn at 3298,3316, 517 filler runs a day on it): the items
//! respawn once per tile, whoever picks first. A bot adding itself to a
//! spawn gets about its rate over (bots there + 1); it works the spawn
//! the fewest bots work (the site pick weighs the crowd).

use crate::method_way::{method_way, spawn_workable};

type Site = (i64, i64, i64);

/// Share of a `ground:<item>` line's rate one more bot gets, given the
/// fleet's seats (site, method, bots): 1 for any other method. A spawn
/// area has ONE seat (`combat::site_capacity`: one picker sweeps its
/// tiles, one item per respawn, 2026-11-24: 67 bots herded on one chaos
/// rune spawn): a free area gives the line its full rate (the respawn
/// is already in it, `method_rate` depletion), an area whose seat
/// another bot holds gives nothing; every workable area seated: 0, the
/// line is no line (the bot takes another).
pub fn crowd_factor(method: &str, seats: &[(Site, String, u32)]) -> f64 {
    if !method.starts_with("ground:") {
        return 1.0;
    }
    let Some((_, way)) = method_way(method) else { return 1.0 };
    let taken = crate::combat::same_resource_seats(method, seats);
    let mut workable = way.sites.iter().filter(|site| spawn_workable(site)).peekable();
    if workable.peek().is_none() {
        return 1.0;
    }
    if workable.any(|site| !crate::combat::site_full(method, *site, &taken)) {
        1.0
    } else {
        0.0
    }
}

#[cfg(test)]
#[path = "spawn_share_tests.rs"]
mod tests;

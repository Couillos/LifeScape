use super::crowd_factor;
use crate::method_way::{method_way, spawn_workable};

fn workable_sites(method: &str) -> Vec<(i64, i64, i64)> {
    method_way(method).expect("way").1.sites.into_iter().filter(spawn_workable).collect()
}

/// A seated spawn gives nothing to the next bot; free areas, other
/// methods and the bot's own absence leave the full rate.
#[test]
fn a_seated_spawn_is_refused_to_the_next_bot() {
    let method = "ground:chaosrune";
    let sites = workable_sites(method);
    assert!(!sites.is_empty());
    let full: Vec<_> = sites.iter().map(|site| (*site, method.to_string(), 1)).collect();
    assert_eq!(crowd_factor(method, &full), 0.0, "every area has its picker");
    assert_eq!(crowd_factor(method, &[]), 1.0);
    let other: Vec<_> = sites.iter().map(|site| (*site, "ground:earthrune".to_string(), 10)).collect();
    assert_eq!(crowd_factor(method, &other), 1.0, "other methods' bots take nothing");
    assert_eq!(crowd_factor("farm:chaosrune", &full), 1.0);
}

/// One seat: the first bot gets the line, the 66 others do not as long as
/// the seat is held; a spawn another area still free keeps its rate.
#[test]
fn one_seat_feeds_one_bot() {
    let method = "ground:waterrune";
    let sites = workable_sites(method);
    let mut seats: Vec<((i64, i64, i64), String, u32)> = Vec::new();
    let mut fed = 0;
    for _ in 0..67 {
        if crowd_factor(method, &seats) > 0.0 {
            fed += 1;
            // The bot takes the first free area (as the site pick does).
            let free = sites.iter().find(|site| !crate::combat::site_full(method, **site, &crate::combat::same_resource_seats(method, &seats))).copied().expect("free area");
            seats.push((free, method.to_string(), 1));
        }
    }
    let areas = sites.iter().fold(Vec::<(i64, i64, i64)>::new(), |mut kept, site| {
        if !kept.iter().any(|other| crate::combat::crowd_bots(*site, &[(*other, 1)]) > 0) {
            kept.push(*site);
        }
        kept
    });
    assert_eq!(fed, areas.len(), "one bot per spawn area");
}

/// A ground spawn's seat count is one per area.
#[test]
fn a_ground_area_has_one_seat() {
    let site = workable_sites("ground:chaosrune")[0];
    assert_eq!(crate::combat::site_capacity("ground:chaosrune", site), Some(1));
}

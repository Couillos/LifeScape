//! Smithing weighed against buying for the ranked weapon.

use crate::gear_smith::{smith_beats_buy, smith_way, weighed_price};

fn bar_price(name: &str) -> i64 {
    if name.ends_with("_bar") { 1_000 } else { 1 }
}

/// A smith at the item's level makes it from bars; a short level or an
/// item no anvil makes has no way.
#[test]
fn the_smithing_level_opens_the_way() {
    let none = |_: &str| 0;
    let way = smith_way("adamant_scimitar", 99, &none, &bar_price).expect("an adamant smith makes scimitars");
    println!("adamant_scimitar: level {}, inputs {:?}, cost {}", way.level, way.inputs, way.cost);
    assert!(way.inputs.iter().any(|(name, _)| name == "adamantite_bar"));
    assert_eq!(smith_way("adamant_scimitar", way.level - 1, &none, &bar_price), None, "one level short");
    assert_eq!(smith_way("rune_mace_of_nothing", 99, &none, &bar_price), None);
}

/// Bars in the pack are free; the smith beats a dearer ask, loses to a
/// cheaper one, and fills the gap when nobody sells.
#[test]
fn smithing_is_weighed_against_the_ask() {
    let none = |_: &str| 0;
    let way = smith_way("adamant_scimitar", 99, &none, &bar_price).expect("way");
    assert!(smith_beats_buy("adamant_scimitar", 99, None, &none, &bar_price), "no seller: smith");
    assert!(smith_beats_buy("adamant_scimitar", 99, Some(way.cost + 1), &none, &bar_price), "dearer ask");
    assert!(!smith_beats_buy("adamant_scimitar", 99, Some(way.cost - 1), &none, &bar_price), "cheaper ask");
    let bars = |name: &str| if name == "adamantite_bar" { 10 } else { 0 };
    assert!(smith_beats_buy("adamant_scimitar", 99, Some(1), &bars, &bar_price), "bars in the pack: free beats any ask");
    assert_eq!(weighed_price("adamant_scimitar", 99, 50_000, &none, &bar_price), way.cost.min(50_000));
    assert_eq!(weighed_price("adamant_scimitar", 1, 50_000, &none, &bar_price), 50_000, "no level: the market price");
}

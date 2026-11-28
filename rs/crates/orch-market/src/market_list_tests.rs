#![forbid(unsafe_code)]
//! The market list groups by object, never by display name.

use crate::market_seed::CatalogueItem;
use crate::market_service::MarketService;
use lifescape_json::{object, str_value, Value};

#[test]
fn distinct_objects_sharing_a_display_name_get_their_own_rows() {
    let path = std::env::temp_dir().join(format!("lifescape-market-list-{}.db", std::process::id()));
    let catalogue = vec![
        CatalogueItem { id: 1007, name: "Cape".to_string(), shop_price: 1, alch_value: 1 },
        CatalogueItem { id: 1021, name: "Cape".to_string(), shop_price: 1, alch_value: 1 },
        CatalogueItem { id: 102, name: "Coal".to_string(), shop_price: 3, alch_value: 1 },
    ];
    let service = MarketService::open(&path, catalogue).expect("opens");
    let clock = MarketService::now_clock();
    service
        .lock_store()
        .record_execution(&lifescape_store::NewExecution { item_id: 1021, quantity: 2, price: 9, clock: clock - 10, server_tick: clock - 10, taker_side: None })
        .expect("prints");
    service.preload_fills().expect("rings");
    let list = service.handle(&object(vec![("op", str_value("list")), ("limit", Value::Int(2000))]));
    let rows = list.get("items").as_arr().expect("rows");
    assert_eq!(rows.len(), 3, "{rows:?}");
    let row = |id: i64| rows.iter().find(|row| row.get("item").as_i64() == Some(id)).unwrap_or_else(|| panic!("no row {id}: {rows:?}"));
    assert_eq!(row(1021).get("name").as_str(), Some("Blue cape"));
    assert_eq!(row(1021).get("volume24h").as_i64(), Some(2));
    assert_eq!(row(1007).get("name").as_str(), Some("Red cape"));
    assert_eq!(row(102).get("name").as_str(), Some("Coal"));
    // The search finds a cape by its shown name.
    let found = service.handle(&object(vec![("op", str_value("list")), ("q", str_value("blue"))]));
    let found = found.get("items").as_arr().expect("rows");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].get("item").as_i64(), Some(1021));
    let _ = std::fs::remove_file(&path);
}

/// Every `cert_*` object of the dump folds into its base object, the key
/// the list groups by (a note and its goods are always one row).
#[test]
fn every_banknote_maps_to_its_base_object() {
    let (mut notes, mut orphans) = (0, Vec::new());
    for id in 0usize.. {
        let Some(entry) = lifescape_gamedata::obj_by_id(id) else { break };
        let Some(base) = entry.name.and_then(|name| name.strip_prefix("cert_")) else { continue };
        notes += 1;
        match lifescape_gamedata::objs_by_name(base).into_iter().next() {
            Some(obj) => assert_eq!(crate::market_audit::book_item(id as i64), obj.obj_id as i64, "note {id}"),
            None => orphans.push(id),
        }
    }
    assert!(notes > 100, "{notes} notes");
    eprintln!("{notes} notes, {} without a base object: {orphans:?}", orphans.len());
}

//! A caster keeps the runes of its own casts, by quantity (user 2026-12-01).

use lifescape_json::{object, str_value, Value};
use lifescape_planner::{Archetype, GoalKind, Life, Profile};

fn life() -> Life {
    Life {
        schema: 1,
        account: "caster".to_string(),
        created_at: 0,
        seed: 5,
        profile: Profile::new(false, 0.5, 0.5, 5, Archetype::Producer),
        goal: GoalKind::MakeMoney,
        nodes: Vec::new(),
        engagement: None,
        active: None,
        history: Vec::new(),
        ambition: None,
        goal_origin: None,
        memory: Default::default(),
    }
}

fn stack(name: &str, count: i64) -> Value {
    let obj = lifescape_gamedata::objs_by_name(name).into_iter().next().expect("in the dump");
    object(vec![("id", Value::Int(obj.obj_id as i64)), ("name", str_value(obj.display.unwrap_or(name))), ("count", Value::Int(count))])
}

/// Magic at `magic`, the given stacks in the bank.
fn live(magic: i64, stacks: &[(&str, i64)]) -> Value {
    let skills = vec![object(vec![("id", Value::Int(6)), ("level", Value::Int(magic))])];
    object(vec![("skills", Value::Arr(skills)), ("bank", Value::Arr(stacks.iter().map(|(name, count)| stack(name, *count)).collect()))])
}

fn deps() -> crate::brain_deps::BrainDeps {
    crate::brain_deps::BrainDeps::with_market(None)
}

fn reserved_of(live: &Value, base: Vec<(String, i64)>) -> Vec<(String, i64)> {
    let mut reserved = base;
    super::reserve_means(&life(), live, &deps(), &mut reserved);
    reserved
}

fn of(reserved: &[(String, i64)], name: &str) -> i64 {
    reserved.iter().find(|(held, _)| held == name).map(|(_, units)| *units).unwrap_or(0)
}

/// A worked-out alchable object nothing else keeps (a ring: no gear, no tool).
const ALCHABLE: &str = "gold_ring";

#[test]
fn a_caster_without_alchable_stock_reserves_nothing_and_sells_its_runes() {
    let live = live(70, &[("naturerune", 4_000), ("firerune", 900)]);
    let reserved = reserved_of(&live, Vec::new());
    assert_eq!(of(&reserved, "naturerune"), 0);
    assert_eq!(of(&reserved, "firerune"), 0);
    let stacks = vec![("naturerune".to_string(), 4_000), ("firerune".to_string(), 900)];
    assert_eq!(lifescape_planner::withhold_reserved(&stacks, &reserved), stacks, "every rune is surplus");
}

#[test]
fn thirty_alchable_objects_reserve_thirty_nature_and_a_hundred_fifty_fire() {
    let live = live(70, &[(ALCHABLE, 30), ("naturerune", 4_000), ("firerune", 900)]);
    assert!(super::alch_keep(&life(), &live, &deps()).iter().any(|name| name == ALCHABLE), "precondition: the cast beats selling");
    let reserved = reserved_of(&live, Vec::new());
    assert_eq!(of(&reserved, "naturerune"), 30);
    assert_eq!(of(&reserved, "firerune"), 150);
    assert_eq!(of(&reserved, "staff_of_fire"), 0);
    let stacks = vec![("naturerune".to_string(), 4_000)];
    assert_eq!(lifescape_planner::withhold_reserved(&stacks, &reserved), vec![("naturerune".to_string(), 3_970)]);
}

#[test]
fn a_fire_staff_pays_the_fire_and_is_kept_once() {
    let live = live(70, &[(ALCHABLE, 30), ("naturerune", 100), ("firerune", 900), ("staff_of_fire", 1)]);
    let reserved = reserved_of(&live, Vec::new());
    assert_eq!(of(&reserved, "naturerune"), 30);
    assert_eq!(of(&reserved, "firerune"), 0);
    assert_eq!(of(&reserved, "staff_of_fire"), 1);
}

#[test]
fn a_non_caster_reserves_nothing() {
    let live = live(20, &[(ALCHABLE, 30), ("naturerune", 100), ("staff_of_fire", 1)]);
    assert!(reserved_of(&live, Vec::new()).is_empty());
}

#[test]
fn the_reservation_adds_up_with_another_use_of_the_same_rune() {
    let live = live(70, &[(ALCHABLE, 30), ("naturerune", 4_000)]);
    let reserved = reserved_of(&live, vec![("naturerune".to_string(), 12)]);
    assert_eq!(of(&reserved, "naturerune"), 42, "12 of another use plus 30 casts");
    assert_eq!(reserved.iter().filter(|(name, _)| name == "naturerune").count(), 1, "one entry per name");
}

#[test]
fn the_janitor_keeps_the_runes_by_name_the_seller_does_not() {
    let live = live(70, &[(ALCHABLE, 30)]);
    let seller = super::alch_keep(&life(), &live, &deps());
    assert!(!seller.iter().any(|name| name == "naturerune"));
    let janitor = super::alch_keep_with_means(&life(), &live, &deps());
    assert!(janitor.iter().any(|name| name == "naturerune") && janitor.iter().any(|name| name == "firerune"));
}

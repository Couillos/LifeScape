//! A need that left with its method (module doc).

use super::{unneeded_inputs, withdraw_unneeded_inputs};
use crate::model::{Archetype, GoalKind, Life, Node, NodeKind, NodeStatus, Profile};
use crate::work_rate::WorkRate;

const SPELL: &str = "fight:magic/fire_strike/ladder";

/// A spell climb that burns air and mind runes, never chaos.
fn spell_rate(method: &str, _level: u8) -> Option<WorkRate> {
    (method == SPELL).then(|| WorkRate {
        actions_6000: 600.0,
        xp_6000: vec![("magic".to_string(), 600.0 * 11.5)],
        flows_6000: vec![("airrune".to_string(), "rune".to_string(), -1200.0), ("mindrune".to_string(), "rune".to_string(), -600.0)],
    })
}

fn obtain(id: &str, item: &str, status: NodeStatus) -> Node {
    let mut node = Node::new(id, NodeKind::ObtainItems { item: item.to_string(), count: 127 }, Vec::new(), 0);
    node.status = status;
    node
}

fn climb(method: Option<&str>, deps: &[&str]) -> Node {
    let mut node = Node::new("n2684", NodeKind::ReachLevel { skill: "magic".to_string(), level: 55 }, deps.iter().map(|dep| dep.to_string()).collect(), 55);
    node.method = method.map(str::to_string);
    node.status = NodeStatus::Pending;
    node
}

fn life_of(nodes: Vec<Node>) -> Life {
    Life {
        schema: 1,
        account: "ryan_park".to_string(),
        created_at: 0,
        seed: 0,
        profile: Profile::new(false, 0.5, 0.5, 0, Archetype::Producer),
        goal: GoalKind::MakeMoney,
        nodes,
        engagement: None,
        active: None,
        history: Vec::new(),
        ambition: None,
        goal_origin: None,
        memory: Default::default(),
    }
}

/// The climb re-resolved to a spell that burns no chaos rune: its chaos
/// obtain leaves (`need_gone`); the obtains of runes it burns stay.
#[test]
fn an_input_the_climbs_method_no_longer_burns_is_withdrawn() {
    let level = |_: &str| 54u8;
    let mut life = life_of(vec![obtain("n2759", "chaosrune", NodeStatus::Ready), obtain("n2760", "airrune", NodeStatus::Ready), climb(Some(SPELL), &["n2759", "n2760"])]);
    assert_eq!(unneeded_inputs(&life, &level, &spell_rate), vec!["n2759".to_string()]);
    let gone = withdraw_unneeded_inputs(&mut life, &level, &spell_rate);
    assert_eq!(gone, vec![("n2759".to_string(), "chaosrune".to_string())]);
    assert_eq!((life.nodes[0].status.clone(), life.nodes[0].last_error.as_str()), (NodeStatus::Abandoned, super::NEED_GONE));
    assert_eq!(life.nodes[1].status, NodeStatus::Ready, "the air runes are still burned");
    assert!(withdraw_unneeded_inputs(&mut life, &level, &spell_rate).is_empty(), "idempotent");
}

/// The need stays when the bot will still use it: a method with no pick
/// yet, an unknown rate, a waiter that is no climb, a second waiter that
/// burns the object, an obtain nobody waits on, the running node.
#[test]
fn a_need_the_bot_may_still_use_stays() {
    let level = |_: &str| 54u8;
    let unknown = |_: &str, _: u8| None;
    let life = life_of(vec![obtain("n2759", "chaosrune", NodeStatus::Ready), climb(None, &["n2759"])]);
    assert!(unneeded_inputs(&life, &level, &spell_rate).is_empty(), "no method picked yet");
    let life = life_of(vec![obtain("n2759", "chaosrune", NodeStatus::Ready), climb(Some(SPELL), &["n2759"])]);
    assert!(unneeded_inputs(&life, &level, &unknown).is_empty(), "consumption unknown: kept");
    let life = life_of(vec![obtain("n2759", "chaosrune", NodeStatus::Ready)]);
    assert!(unneeded_inputs(&life, &level, &spell_rate).is_empty(), "nobody waits on it: a goal's own need");
    let money = Node::new("n9", NodeKind::MakeMoney, vec!["n2759".to_string()], 0);
    let life = life_of(vec![obtain("n2759", "chaosrune", NodeStatus::Ready), money]);
    assert!(unneeded_inputs(&life, &level, &spell_rate).is_empty(), "a non-climb waiter keeps it");
    let mut other = climb(Some(SPELL), &["n2759"]);
    other.id = "n2700".to_string();
    other.method = Some("fight:magic/chaos_bolt/ladder".to_string());
    let life = life_of(vec![obtain("n2759", "chaosrune", NodeStatus::Ready), climb(Some(SPELL), &["n2759"]), other]);
    assert!(unneeded_inputs(&life, &level, &spell_rate).is_empty(), "another waiter's method is unknown to the rate: kept");
    let mut running = life_of(vec![obtain("n2759", "chaosrune", NodeStatus::Active), climb(Some(SPELL), &["n2759"])]);
    assert!(unneeded_inputs(&running, &level, &spell_rate).is_empty(), "a running node is left to its report");
    running.nodes[0].status = NodeStatus::Done;
    assert!(unneeded_inputs(&running, &level, &spell_rate).is_empty(), "a done node is no need to withdraw");
}

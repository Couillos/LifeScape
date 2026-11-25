//! Live 2026-11-24 (nathan_t, owen_wood): the steel bars a set-aside
//! milestone's parked buy brought were counted as an answer's product.

use super::{parked_buy_items, reserve_entry, reserved_stock, resource_in_hand, RESERVE_TAG};
use crate::ambition::{Ambition, Milestone, MilestoneStatus, Target};
use crate::bid_trade::WAIT_ANSWER_TAG;
use crate::model::{Archetype, GoalKind, HistoryEntry, Life, Node, NodeKind, NodeStatus, Profile};

fn entry(node: &str, outcome: &str) -> HistoryEntry {
    HistoryEntry { node: node.to_string(), started: 0, ended: 0, outcome: outcome.to_string() }
}

fn buy_node(id: &str, item: &str) -> Node {
    let mut node = Node::new(id, NodeKind::ObtainItems { item: item.to_string(), count: 2315 }, Vec::new(), 2315);
    node.status = NodeStatus::Ready;
    node.method = Some("market:buy".to_string());
    node
}

fn nathan(stone_status: MilestoneStatus) -> Life {
    let milestone = Milestone {
        id: "m1".to_string(),
        label: "produire 73 rune_axe".to_string(),
        target: Target::Produce { item: "rune_axe".to_string(), count: 73, skill: "smithing".to_string() },
        status: stone_status,
        progress: (0, 73),
        blocked_count: 0,
        origin: "ladder".to_string(),
    };
    let ambition = Ambition {
        kind: "smith".to_string(),
        label: "smith".to_string(),
        groups: Vec::new(),
        why: "random".to_string(),
        milestones: vec![milestone],
        drawn_at_tick: 0,
        drawn_at: 0,
        rung: 0,
        revisions: Vec::new(),
        pin: None,
        draw_rule: "need".to_string(),
    };
    Life {
        schema: 1,
        account: "nathan_t".to_string(),
        created_at: 0,
        seed: 1,
        profile: Profile::new(false, 0.5, 0.5, 1, Archetype::Producer),
        goal: GoalKind::Produce { item: "steel_bar".to_string(), count: 63 },
        nodes: vec![buy_node("n3261", "steel_bar")],
        engagement: None,
        active: None,
        history: vec![entry("n3261", "awaiting_fill")],
        ambition: Some(ambition),
        goal_origin: Some("bid:steel_bar".to_string()),
        memory: Default::default(),
    }
}

/// The history after the set-aside and the draw of the answer.
fn aside(life: &mut Life, held_then: i64) {
    let entry_text = reserve_entry(life, &|_| held_then).expect("a parked buy");
    life.history.push(entry("goal", &entry_text));
    life.history.push(entry("goal", "done:smithing"));
    life.history.push(entry("goal", "next:produce steel_bar 63 (bid:steel_bar)"));
    life.history.push(entry("goal", &format!("{WAIT_ANSWER_TAG}bid:steel_bar")));
}

#[test]
fn the_parked_buys_items_are_noted_with_the_stock_held() {
    let life = nathan(MilestoneStatus::Pending);
    assert_eq!(parked_buy_items(&life), vec!["steel_bar".to_string()]);
    assert_eq!(reserve_entry(&life, &|_| 4), Some(format!("{RESERVE_TAG}steel_bar=4")));
}

#[test]
fn a_buy_not_posted_reserves_nothing() {
    let mut life = nathan(MilestoneStatus::Pending);
    life.history.clear();
    assert_eq!(reserve_entry(&life, &|_| 0), None);
}

#[test]
fn the_filled_buy_is_the_milestones_not_the_answers_product() {
    let mut life = nathan(MilestoneStatus::Pending);
    aside(&mut life, 0);
    assert_eq!(reserved_stock(&life.history), vec![("steel_bar".to_string(), 0)]);
    assert_eq!(resource_in_hand(&life, &|_| 0), None, "nothing filled yet: the answer goes on");
    assert_eq!(resource_in_hand(&life, &|_| 99), Some(("steel_bar".to_string(), 99)), "99 bars: they feed the climb");
}

#[test]
fn stock_held_before_the_set_aside_is_no_fill() {
    let mut life = nathan(MilestoneStatus::Pending);
    aside(&mut life, 40);
    assert_eq!(resource_in_hand(&life, &|_| 40), None);
    assert_eq!(resource_in_hand(&life, &|_| 41), Some(("steel_bar".to_string(), 1)));
}

#[test]
fn nothing_is_owed_once_the_ambition_goal_is_drawn_again() {
    let mut life = nathan(MilestoneStatus::Pending);
    aside(&mut life, 0);
    life.history.push(entry("goal", "next:reach smithing 86"));
    assert_eq!(resource_in_hand(&life, &|_| 99), None);
}

#[test]
fn no_open_milestone_owes_nothing() {
    let mut life = nathan(MilestoneStatus::Done);
    aside(&mut life, 0);
    assert_eq!(resource_in_hand(&life, &|_| 99), None);
}

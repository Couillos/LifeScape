//! Live 2026-11-26 (tom_king, mage): « équiper le meilleur magic » waits on
//! a black_robe bid, magic 60 and 70 pending behind it.

use super::{has_other_work, is_equip_milestone, wait_entry, waiting_keys, EQUIP_WAIT_TAG};
use crate::ambition::{Ambition, Milestone, MilestoneStatus, Target};
use crate::model::{Archetype, GoalKind, HistoryEntry, Life, Node, NodeKind, NodeStatus, Profile};

fn entry(node: &str, outcome: &str) -> HistoryEntry {
    HistoryEntry { node: node.to_string(), started: 0, ended: 0, outcome: outcome.to_string() }
}

fn stone(id: &str, target: Target, status: MilestoneStatus) -> Milestone {
    Milestone { id: id.to_string(), label: id.to_string(), target, status, progress: (0, 1), blocked_count: 0, origin: "ladder".to_string() }
}

/// m1 equip (active), m2 magic 60, m3 magic 70; the black_robe bid parked.
pub(crate) fn tom_king() -> Life {
    let ambition = Ambition {
        kind: "mage".to_string(),
        label: "mage".to_string(),
        groups: Vec::new(),
        why: "random".to_string(),
        milestones: vec![
            stone("m1", Target::Equip { style: "magic".to_string() }, MilestoneStatus::Active),
            stone("m2", Target::Level { skill: "magic".to_string(), level: 60 }, MilestoneStatus::Pending),
            stone("m3", Target::Level { skill: "magic".to_string(), level: 70 }, MilestoneStatus::Pending),
        ],
        drawn_at_tick: 0,
        drawn_at: 0,
        rung: 0,
        revisions: Vec::new(),
        pin: None,
        draw_rule: "need".to_string(),
    };
    let mut robe = Node::new("n10", NodeKind::ObtainItems { item: "black_robe".to_string(), count: 1 }, Vec::new(), 1);
    robe.status = NodeStatus::Ready;
    robe.method = Some("market:buy".to_string());
    Life {
        schema: 1,
        account: "tom_king".to_string(),
        created_at: 0,
        seed: 1,
        profile: Profile::new(false, 0.5, 0.5, 1, Archetype::Producer),
        goal: GoalKind::EquipBest { style: "magic".to_string() },
        nodes: vec![robe],
        engagement: None,
        active: None,
        history: vec![entry("n10", "awaiting_fill")],
        ambition: Some(ambition),
        goal_origin: Some("m1".to_string()),
        memory: Default::default(),
    }
}

fn marked(held: i64) -> Life {
    let mut life = tom_king();
    let text = wait_entry(&life, "m1", &|_| held).expect("a parked buy");
    life.history.push(entry("goal", &text));
    life
}

#[test]
fn the_marker_names_the_milestone_and_the_stock() {
    let life = tom_king();
    assert_eq!(wait_entry(&life, "m1", &|_| 0).as_deref(), Some(&*format!("{EQUIP_WAIT_TAG}m1|black_robe=0")));
    let mut bare = tom_king();
    bare.nodes.clear();
    assert_eq!(wait_entry(&bare, "m1", &|_| 0), None, "no parked buy, no marker");
    assert!(is_equip_milestone(&life, "m1") && !is_equip_milestone(&life, "m2"));
    assert!(has_other_work(&life, "m1"));
}

#[test]
fn an_unfilled_buy_skips_the_equip_milestone_and_the_next_level_is_drawn() {
    let life = marked(0);
    assert_eq!(waiting_keys(&life, &|_| 0), vec!["milestone:mage/m1".to_string()]);
    let drawn = crate::draw_goal_origin_held(&life, &|_| 57, &|_| 0, &|_| false, &|_| 0).expect("a goal");
    assert_eq!(drawn.1.as_deref(), Some("m2"), "magic 60, not the equip goal: {drawn:?}");
    assert_eq!(drawn.0, GoalKind::MaxSkills { skills: vec!["magic".to_string()], level: 60 });
    // Without the marker the first drawable (the equip) is drawn.
    let plain = crate::draw_goal_origin_held(&tom_king(), &|_| 57, &|_| 0, &|_| false, &|_| 0).expect("a goal");
    assert_eq!(plain.1.as_deref(), Some("m1"));
}

#[test]
fn the_piece_in_hand_draws_the_equip_milestone_again() {
    let life = marked(0);
    assert!(waiting_keys(&life, &|item| i64::from(item == "black_robe")).is_empty());
    let drawn = crate::draw_goal_origin_held(&life, &|_| 57, &|_| 0, &|_| false, &|item| i64::from(item == "black_robe")).expect("a goal");
    assert_eq!(drawn.1.as_deref(), Some("m1"), "worn at last");
}

#[test]
fn a_bid_off_the_book_or_a_done_milestone_lifts_the_marker() {
    let mut gone = marked(0);
    gone.nodes[0].status = NodeStatus::Abandoned;
    assert!(waiting_keys(&gone, &|_| 0).is_empty(), "the bid left the book: the equip goal posts it again");
    let mut done = marked(0);
    done.ambition.as_mut().expect("ambition").milestones[0].status = MilestoneStatus::Done;
    assert!(waiting_keys(&done, &|_| 0).is_empty());
}

#[test]
fn the_latest_marker_wins() {
    let mut life = marked(0);
    // The robe came (1 held), was lost, the equip waits again from 1.
    let again = wait_entry(&life, "m1", &|_| 1).expect("marker");
    life.history.push(entry("goal", &again));
    assert_eq!(waiting_keys(&life, &|_| 1).len(), 1);
    assert!(waiting_keys(&life, &|_| 2).is_empty());
}

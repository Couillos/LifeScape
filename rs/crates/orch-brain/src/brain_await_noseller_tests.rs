use super::{settle_with, FillMarket};
use lifescape_planner::{Archetype, GoalKind, Life, Node, NodeKind, NodeStatus, Profile};
use std::cell::Cell;

struct Market {
    seller: bool,
    closed: Cell<usize>,
}

impl FillMarket for Market {
    fn buy_closed(&self, _item: &str) -> bool {
        false
    }
    fn close_need(&self, _item: &str) -> usize {
        self.closed.set(self.closed.get() + 1);
        1
    }
    fn has_seller(&self, _item: &str) -> bool {
        self.seller
    }
}

/// nathan_t 2026-11-25: smithing 86->88 blocked on 976 runite bars, a
/// bid on the book, nobody sells: the climb is freed, not left to idle.
fn nathan() -> Life {
    let mut life = Life {
        schema: 1,
        account: "nathan_t".to_string(),
        created_at: 0,
        seed: 0,
        profile: Profile::new(false, 0.5, 0.5, 0, Archetype::Producer),
        goal: GoalKind::MakeMoney,
        nodes: Vec::new(),
        engagement: None,
        active: None,
        history: Vec::new(),
        ambition: None,
        goal_origin: None,
        memory: Default::default(),
    };
    let mut obtain = Node::new("n3566", NodeKind::ObtainItems { item: "runite_bar".to_string(), count: 976 }, Vec::new(), 0);
    obtain.method = Some("market:buy".to_string());
    obtain.status = NodeStatus::Active;
    let mut climb = Node::new("n3551", NodeKind::ReachLevel { skill: "smithing".to_string(), level: 88 }, vec!["n3566".to_string()], 88);
    climb.method = Some("smith:rune_dagger".to_string());
    climb.status = NodeStatus::Pending;
    life.nodes.push(obtain);
    life.nodes.push(climb);
    life
}

#[test]
fn a_climb_blocked_on_an_unsold_input_is_re_resolved_not_left_to_the_fillers() {
    let mut life = nathan();
    let market = Market { seller: false, closed: Cell::new(0) };
    let outcome = settle_with(&mut life, 0, "runite_bar", 976, 0, 700, 6000, &market);
    assert!(!outcome.waiting);
    assert_eq!(market.closed.get(), 0, "the bid stays on the book");
    assert_eq!(life.nodes[0].status, NodeStatus::Done);
    assert_eq!((life.nodes[1].status.clone(), life.nodes[1].method.clone()), (NodeStatus::Ready, None), "the climb picks its method afresh");
}

#[test]
fn a_seller_on_the_book_or_a_young_wait_keeps_waiting() {
    let mut life = nathan();
    let sold = Market { seller: true, closed: Cell::new(0) };
    assert!(settle_with(&mut life, 0, "runite_bar", 976, 0, 700, 6000, &sold).waiting);
    let none = Market { seller: false, closed: Cell::new(0) };
    assert!(settle_with(&mut life, 0, "runite_bar", 976, 0, 10, 6000, &none).waiting, "a young wait gives the book time");
}

/// The same chain one level deeper (live 2026-11-25 14:36): the unsold
/// ore feeds the runite bars obtain, which feeds the climb.
#[test]
fn an_unsold_ore_two_levels_under_the_climb_frees_the_climb() {
    let mut life = nathan();
    life.nodes[0].kind = NodeKind::ObtainItems { item: "runite_bar".to_string(), count: 976 };
    life.nodes[0].status = NodeStatus::Pending;
    let mut ore = Node::new("n3568", NodeKind::ObtainItems { item: "runite_ore".to_string(), count: 976 }, Vec::new(), 0);
    ore.method = Some("market:buy".to_string());
    ore.status = NodeStatus::Active;
    life.nodes[0].deps = vec!["n3568".to_string()];
    life.nodes.push(ore);
    let market = Market { seller: false, closed: Cell::new(0) };
    let outcome = settle_with(&mut life, 2, "runite_ore", 976, 0, 700, 6000, &market);
    assert!(!outcome.waiting);
    let status = |id: &str| life.nodes.iter().find(|node| node.id == id).unwrap().clone();
    assert_eq!(status("n3568").status, NodeStatus::Done);
    assert_eq!(status("n3566").status, NodeStatus::Done, "the bars obtain between is closed too");
    assert_eq!((status("n3551").status, status("n3551").method), (NodeStatus::Ready, None));
    assert_eq!(market.closed.get(), 0, "bids stay");
}

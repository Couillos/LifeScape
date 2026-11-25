use super::{climb_above, release_climb};
use crate::model::{Life, Node, NodeKind, NodeStatus};
use crate::{Archetype, GoalKind, Profile};

/// nathan_t 2026-11-25: climb n3551 (smithing 88) <- runite_bar n3566 <-
/// runite_ore n3568, a next climb n3552 behind the first.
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
    let mut ore = Node::new("n3568", NodeKind::ObtainItems { item: "runite_ore".to_string(), count: 976 }, Vec::new(), 0);
    ore.status = NodeStatus::Abandoned;
    ore.last_error = "market order for 976 runite_ore unfilled".to_string();
    let mut bar = Node::new("n3566", NodeKind::ObtainItems { item: "runite_bar".to_string(), count: 976 }, vec!["n3568".to_string()], 0);
    bar.status = NodeStatus::Abandoned;
    bar.last_error = "dependency n3568 abandoned".to_string();
    let mut climb = Node::new("n3551", NodeKind::ReachLevel { skill: "smithing".to_string(), level: 88 }, vec!["n3566".to_string()], 88);
    climb.status = NodeStatus::Abandoned;
    climb.method = Some("smith:rune_dagger".to_string());
    climb.last_error = "dependency n3566 abandoned".to_string();
    let mut next = Node::new("n3552", NodeKind::ReachLevel { skill: "smithing".to_string(), level: 90 }, vec!["n3551".to_string()], 90);
    next.status = NodeStatus::Abandoned;
    next.last_error = "dependency n3551 abandoned".to_string();
    life.nodes.extend([ore, bar, climb, next]);
    life
}

#[test]
fn the_climb_is_found_two_levels_above_the_unsold_ore() {
    let life = nathan();
    let (climb, chain) = climb_above(&life, "n3568").expect("a climb above");
    assert_eq!(life.nodes[climb].id, "n3551");
    let mut ids: Vec<&str> = chain.iter().map(|at| life.nodes[*at].id.as_str()).collect();
    ids.sort_unstable();
    assert_eq!(ids, vec!["n3566", "n3568"]);
    assert!(climb_above(&life, "n3552").is_none(), "nothing climbs above the last node");
}

#[test]
fn releasing_closes_the_chain_and_frees_the_climb_with_its_followers() {
    let mut life = nathan();
    let (climb, chain) = climb_above(&life, "n3568").unwrap();
    release_climb(&mut life, climb, &chain);
    let status = |id: &str| life.nodes.iter().find(|node| node.id == id).unwrap().clone();
    assert_eq!(status("n3568").status, NodeStatus::Done);
    assert_eq!(status("n3566").status, NodeStatus::Done);
    assert_eq!((status("n3551").status, status("n3551").method), (NodeStatus::Ready, None));
    assert_ne!(status("n3552").status, NodeStatus::Abandoned, "the next climb waits on the first again");
}

struct Reader(bool);

impl crate::upkeep_graph::RescueReader for Reader {
    fn wallet(&self) -> i64 {
        10_000_000
    }
    fn facts(&self, _life: &Life, _node: &Node) -> crate::upkeep_graph::RouteFacts {
        crate::upkeep_graph::RouteFacts { best_ask: None, price: 7566, held: 0, committed: 0 }
    }
    fn climb_alternative(&self, _life: &Life, _climb: &Node) -> bool {
        self.0
    }
}

fn stuck_nathan() -> Life {
    let mut life = nathan();
    life.nodes[0].last_error = crate::market_unfilled_error(976, "runite_ore", 6000, 0, 0);
    life.history.push(crate::model::HistoryEntry { node: "n3568".to_string(), started: 90, ended: 95, outcome: "abandoned".to_string() });
    life
}

/// 14:57 live: the unfilled ore was farmed (`rescued off the market`)
/// though the climb could train on iron bars. With a stock alternative
/// the climb is released and the ore never farmed; without, the old
/// production rescue stands.
#[test]
fn the_production_rescue_gives_way_to_a_climb_that_trains_on_stock() {
    let mut lines = Vec::new();
    let mut life = stuck_nathan();
    assert!(crate::upkeep_graph::market_rescue(&mut life, &Reader(true), 100, &mut |line| lines.push(line)));
    assert!(lines.iter().any(|line| line.contains("not farmed")), "{lines:?}");
    assert!(!lines.iter().any(|line| line.contains("produced instead")), "{lines:?}");
    assert_eq!((life.nodes[2].status.clone(), life.nodes[2].method.clone()), (NodeStatus::Ready, None));
    assert_eq!(life.nodes[0].status, NodeStatus::Done);

    let mut lines = Vec::new();
    let mut life = stuck_nathan();
    assert!(crate::upkeep_graph::market_rescue(&mut life, &Reader(false), 100, &mut |line| lines.push(line)));
    assert!(lines.iter().any(|line| line.contains("produced instead of bought again")), "{lines:?}");
}

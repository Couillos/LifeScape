//! Tests of the named status moves of `lifecycle.rs` used by the brain
//! (report fold, launch pass, market wait, tutorial gate): no status is
//! written outside the lifecycle.

use super::{complete_node, end_engagement, insert_ready, mark_launched, normalize, reached_live, record_block_from, retry_uncounted};
use crate::model::{Archetype, Engagement, GoalKind, Life, Node, NodeKind, NodeStatus, Profile};

fn life_of(nodes: Vec<Node>) -> Life {
    Life {
        schema: 1,
        account: "t00".to_string(),
        created_at: 0,
        seed: 7,
        profile: Profile::new(false, 0.5, 0.5, 7, Archetype::Producer),
        goal: GoalKind::MaxSkills { skills: vec!["attack".to_string()], level: 55 },
        nodes,
        engagement: None,
        active: None,
        history: Vec::new(),
        ambition: None,
        goal_origin: None,
        memory: Default::default(),
    }
}

fn running(kind: NodeKind) -> Life {
    let mut node = Node::new("n1", kind, Vec::new(), 10);
    node.status = NodeStatus::Ready;
    node.method = Some("fight:melee/cows".to_string());
    let mut life = life_of(vec![node]);
    mark_launched(&mut life, 0);
    life
}

#[test]
fn complete_node_closes_releases_and_ends_its_engagement() {
    let mut life = running(NodeKind::MakeMoney);
    life.engagement = Some(Engagement { node: "n1".to_string(), min_ticks: 6000, max_ticks: 9000, chosen: 9000 });
    complete_node(&mut life, 0, 42);
    assert_eq!(life.nodes[0].status, NodeStatus::Done);
    assert_eq!(life.nodes[0].progress_current, 42, "the caller's proof is the progress");
    assert!(life.active.is_none(), "lock released");
    assert!(life.engagement.is_none(), "the engagement of a done node ends");
    assert!(normalize(&mut life).is_empty(), "already normal");
}

#[test]
fn retry_uncounted_never_spends_the_failure_budget() {
    let mut life = running(NodeKind::ReachLevel { skill: "attack".to_string(), level: 10 });
    retry_uncounted(&mut life, 0);
    assert_eq!(life.nodes[0].status, NodeStatus::Ready);
    assert!(life.nodes[0].method.is_none(), "fresh resolve next pass");
    assert!(life.active.is_none());
    assert_eq!((life.nodes[0].failures, life.nodes[0].blocks), (0, 0), "uncounted");
}

#[test]
fn end_engagement_closes_money_and_retries_levels() {
    let mut money = running(NodeKind::MakeMoney);
    end_engagement(&mut money, 0);
    assert_eq!(money.nodes[0].status, NodeStatus::Done, "one money engagement is the task");
    assert!(money.active.is_none());
    let mut level = running(NodeKind::ReachLevel { skill: "attack".to_string(), level: 10 });
    end_engagement(&mut level, 0);
    assert_eq!(level.nodes[0].status, NodeStatus::Ready, "a level keeps climbing");
    assert!(level.active.is_none());
}

#[test]
fn insert_ready_files_a_launchable_node() {
    let mut life = life_of(Vec::new());
    let index = insert_ready(&mut life, Node::new("n1", NodeKind::SpaceCleanup, Vec::new(), 0));
    assert_eq!(index, 0);
    assert_eq!(life.nodes[0].status, NodeStatus::Ready);
    assert!(normalize(&mut life).is_empty(), "ready without deps is normal");
}

/// A level a production needs climbs from the live level: no tranche at
/// or below what the bot already has (smithing 16 needs only 16 -> 18).
#[test]
fn level_blocks_climb_from_the_live_level() {
    let mut node = Node::new("n1", NodeKind::ObtainItems { item: "steel_bar".to_string(), count: 1 }, Vec::new(), 1);
    node.status = NodeStatus::Ready;
    let mut life = life_of(vec![node]);
    mark_launched(&mut life, 0);
    let live = |skill: &str| if skill == "smithing" { 16 } else { 1 };
    record_block_from(&mut life, 0, &["level:smithing:18".to_string()], &live);
    let climbs: Vec<(u8, String)> = life
        .nodes
        .iter()
        .filter_map(|node| match &node.kind {
            NodeKind::ReachLevel { skill, level } if skill == "smithing" => {
                Some((*level, node.alternatives.first().map(|alt| alt.method.clone()).unwrap_or_default()))
            }
            _ => None,
        })
        .collect();
    assert_eq!(climbs.len(), 1, "one tranche 16 -> 18, got {climbs:?}");
    assert_eq!(climbs[0].0, 18);
    assert_eq!(climbs[0].1, crate::tranches::reach_method("smithing", 16), "the tier open at the live level");
}

/// b8jxrdd2: "attack 10" ran 18 015 ticks at attack 45. The live level
/// proves a stale tranche done; unknown levels (1) never do.
#[test]
fn live_levels_prove_stale_climbs_done() {
    let attack = Node::new("n1", NodeKind::ReachLevel { skill: "attack".to_string(), level: 10 }, Vec::new(), 10);
    assert_eq!(reached_live(&attack, &|skill| if skill == "attack" { 45 } else { 1 }, 3), Some(45));
    assert_eq!(reached_live(&attack, &|_| 1, 3), None, "unknown level never closes");
    assert_eq!(reached_live(&attack, &|_| 9, 3), None, "one short still climbs");
    let combat = Node::new("n2", NodeKind::ReachCombat { level: 15 }, Vec::new(), 15);
    assert_eq!(reached_live(&combat, &|_| 1, 20), Some(20));
    assert_eq!(reached_live(&combat, &|_| 99, 14), None, "combat reads the combat level");
    let obtain = Node::new("n3", NodeKind::ObtainItems { item: "feather".to_string(), count: 1 }, Vec::new(), 1);
    assert_eq!(reached_live(&obtain, &|_| 99, 126), None, "only climbs");
}

/// User rule 2026-11-13 (no idle bot): a placed market buy rests on the
/// book while the bot works on. The node leaves the lock, stays ready
/// with its `market:buy` method (the brain skips it while it waits) and
/// survives `normalize` unchanged.
#[test]
fn a_market_wait_parks_without_the_lock() {
    let mut node = Node::new("n1", NodeKind::ObtainItems { item: "amulet_of_power".to_string(), count: 1 }, Vec::new(), 1);
    node.status = NodeStatus::Ready;
    node.method = Some("market:buy".to_string());
    let mut life = life_of(vec![node]);
    mark_launched(&mut life, 0);
    super::park_for_fill(&mut life, 0);
    assert_eq!(life.active, None, "the worker is free");
    assert_eq!((life.nodes[0].status.clone(), life.nodes[0].method.as_deref()), (NodeStatus::Ready, Some("market:buy")));
    assert!(normalize(&mut life).is_empty(), "a parked wait is a valid state");
    assert_eq!(life.nodes[0].method.as_deref(), Some("market:buy"));
}

/// Live 2026-11-13 (t01 defence 30, eric_smith attack 50, bb4v5d9m): the
/// melee ladder eats its 20 shrimps in two minutes of guards, blocks on
/// food, the brain cooks 20 more, and so on: every refill counted one
/// block although each fight earned XP, so the 4th refill abandoned the
/// climb and banned the skill. XP earned in the run is real progress: it
/// clears the block count like a level does.
#[test]
fn xp_earned_clears_the_block_count() {
    let mut life = running(NodeKind::ReachLevel { skill: "defence".to_string(), level: 30 });
    for _ in 0..super::MAX_BLOCKS {
        record_block_from(&mut life, 0, &["shrimp".to_string()], &|_| 29);
        super::record_xp(&mut life, 0, 0);
        life.nodes[0].status = NodeStatus::Ready;
        mark_launched(&mut life, 0);
    }
    assert_eq!(life.nodes[0].blocks, super::MAX_BLOCKS, "blocks without XP still count");
    super::record_xp(&mut life, 0, 1_520);
    assert_eq!(life.nodes[0].blocks, 0, "a fight that earned XP is progress");
    let fold = record_block_from(&mut life, 0, &["shrimp".to_string()], &|_| 29);
    assert_eq!(fold, super::FailureFold::Retry, "the next refill is never the abandon");
}

/// Live 2026-11-22 (owen_wood n2966, wolfe_carl): a production run that
/// made units and then ended `blocked` on its inputs running out is a
/// normal stock-out, not a block: units made clear the count like XP
/// does, so a node that keeps producing is never abandoned or banned.
#[test]
fn units_made_clear_the_block_count() {
    let mut life = running(NodeKind::ReachLevel { skill: "smithing".to_string(), level: 30 });
    for _ in 0..super::MAX_BLOCKS {
        record_block_from(&mut life, 0, &["coal".to_string()], &|_| 29);
        life.nodes[0].status = NodeStatus::Ready;
        mark_launched(&mut life, 0);
    }
    assert_eq!(life.nodes[0].blocks, super::MAX_BLOCKS);
    super::record_made(&mut life, 0, 0);
    assert_eq!(life.nodes[0].blocks, super::MAX_BLOCKS, "nothing made: still a block");
    super::record_made(&mut life, 0, 37);
    assert_eq!(life.nodes[0].blocks, 0, "37 units made: a stock-out");
}

/// t01 n8 (cook 10 -> 20 on trout) depended on itself: a level block of
/// the node's own skill reused the blocked node as the open climb, a
/// one-node cycle `normalize` abandoned. The blocked node is never its
/// own dependency.
#[test]
fn a_level_block_never_reuses_the_blocked_node() {
    let mut life = running(NodeKind::ReachLevel { skill: "cooking".to_string(), level: 20 });
    life.nodes[0].method = Some("cook/raw_trout".to_string());
    // The next tranche (cooking 30) waits on the blocked one: reusing it
    // would close a two-node cycle (t01 n8 <-> n9).
    life.nodes.push(Node::new("n2", NodeKind::ReachLevel { skill: "cooking".to_string(), level: 30 }, vec!["n1".to_string()], 30));
    record_block_from(&mut life, 0, &["level:cooking:15".to_string()], &|_| 10);
    assert!(!life.nodes[0].deps.iter().any(|dep| dep == "n1" || dep == "n2"), "cycle dependency: {:?}", life.nodes[0].deps);
    assert!(!life.nodes[0].deps.is_empty(), "a fresh 10 -> 15 climb is filed");
    assert!(normalize(&mut life).iter().all(|change| !change.contains("cycle")), "no cycle");
    assert_ne!(life.nodes[0].status, NodeStatus::Abandoned);
}

/// Live 2026-11-22 wolfe_carl: sibling drop-farm nodes blocked on the same
/// food file ONE obtain of a full load between them (the first creates it,
/// the others reuse it as their dependency and wait on it).
#[test]
fn sibling_fights_blocked_on_food_share_one_full_load_obtain() {
    let farm = |number: u32| {
        let mut node = Node::new(&format!("n{number}"), NodeKind::ObtainItems { item: "uncut_sapphire".to_string(), count: 100 }, Vec::new(), 100);
        node.status = NodeStatus::Ready;
        node.method = Some("farm:uncut_sapphire".to_string());
        node
    };
    let mut life = life_of(vec![farm(1), farm(2), farm(3)]);
    for index in 0..3 {
        record_block_from(&mut life, index, &["swordfish".to_string()], &|_| 1);
    }
    let foods: Vec<&Node> = life.nodes.iter().filter(|node| matches!(&node.kind, NodeKind::ObtainItems { item, .. } if item == "swordfish")).collect();
    assert_eq!(foods.len(), 1, "one food sub-task for the three siblings");
    assert!(matches!(&foods[0].kind, NodeKind::ObtainItems { count, .. } if *count == crate::replan::FOOD_BATCH));
    for node in life.nodes.iter().filter(|node| node.id != foods[0].id) {
        assert_eq!(node.deps, vec![foods[0].id.clone()], "{} waits on the food", node.id);
        assert_eq!(node.status, NodeStatus::Pending);
    }
}

/// A shop trip that ends with the obtain still open sold only part: the
/// node remembers it, so the next resolve sends the rest to the market
/// (user 2026-11-25, shop first then market).
#[test]
fn a_shop_trip_ending_open_leaves_the_part_sold_marker() {
    let mut life = running(NodeKind::ObtainItems { item: "chaosrune".to_string(), count: 127 });
    life.nodes[0].method = Some("shop:buy".to_string());
    end_engagement(&mut life, 0);
    assert!(crate::bans_scope::shop_fell_short(&life.nodes[0].last_error), "{}", life.nodes[0].last_error);
    assert_eq!(life.nodes[0].method, None);
}

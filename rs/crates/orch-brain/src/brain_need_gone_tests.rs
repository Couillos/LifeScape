//! The withdrawn need closes its bid through the orphan sweep.

use lifescape_planner::work_rate::WorkRate;
use lifescape_planner::{Archetype, GoalKind, Life, Node, NodeKind, NodeStatus, Profile};

const SPELL: &str = "fight:magic/fire_strike/ladder";

fn spell_rate(method: &str, _level: u8) -> Option<WorkRate> {
    (method == SPELL).then(|| WorkRate { actions_6000: 600.0, xp_6000: vec![("magic".to_string(), 6900.0)], flows_6000: vec![("airrune".to_string(), "rune".to_string(), -1200.0)] })
}

fn obtain(id: &str, item: &str) -> Node {
    let mut node = Node::new(id, NodeKind::ObtainItems { item: item.to_string(), count: 127 }, Vec::new(), 0);
    node.status = NodeStatus::Ready;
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

fn need_bid(order_id: i64, item: &str) -> lifescape_store::Order {
    lifescape_store::Order {
        order_id,
        account: "ryan_park".to_string(),
        side: lifescape_store::OrderSide::Buy,
        item_id: lifescape_gamedata::objs_by_name(item).into_iter().next().map(|obj| obj.obj_id as i64).unwrap_or(-1),
        quantity: 127,
        remaining: 127,
        price: 64,
        status: lifescape_store::OrderStatus::Open,
        dormant: false,
        created_clock: 0,
        updated_clock: 0,
        replaces: None,
        root_id: order_id,
        root_clock: 0,
        motive: crate::market_lineage::NEED.to_string(),
        cancel_reason: String::new(),
        ceiling: Some(23397),
        ask_limit: None,
    }
}

/// Live 2026-11-25: the climb re-resolved to a spell with no chaos rune,
/// its chaos obtain stayed open and kept its bid on the book. The need
/// leaves with the method: the sweep cancels the bid; a bid whose object
/// another open obtain still wants, or a rune the spell burns, stays.
#[test]
fn a_climb_that_dropped_chaos_runes_cancels_their_bid() {
    let mut climb = Node::new("n2684", NodeKind::ReachLevel { skill: "magic".to_string(), level: 55 }, vec!["n2759".to_string(), "n2760".to_string()], 55);
    climb.method = Some(SPELL.to_string());
    climb.status = NodeStatus::Pending;
    let mut life = life_of(vec![obtain("n2759", "chaosrune"), obtain("n2760", "airrune"), climb]);
    let rows = vec![need_bid(1, "chaosrune"), need_bid(2, "airrune")];
    let name_of = crate::brain_gear::name_of;
    let sweep = |life: &Life| crate::brain_market::orphan_needs(&rows, &crate::brain_wishlist::wanted_names(life), &name_of);
    assert!(sweep(&life).is_empty(), "before: both obtains are open");
    let level_of = |_: &str| 54u8;
    assert_eq!(lifescape_planner::need_withdraw::withdraw_unneeded_inputs(&mut life, &level_of, &spell_rate).len(), 1);
    assert_eq!(sweep(&life), vec![1], "the chaos bid goes, the air runes' stays");
    // Another open obtain for chaos runes (a second need) keeps the bid.
    life.nodes.push(obtain("n3000", "chaosrune"));
    assert!(sweep(&life).is_empty(), "another open node wants chaos runes");
}

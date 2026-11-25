use super::smithing_pick;

fn held_of<'a>(stock: &'a [(&'a str, i64)]) -> impl Fn(&str) -> i64 + 'a {
    move |item| stock.iter().find(|(name, _)| *name == item).map(|(_, count)| *count).unwrap_or(0)
}

/// Live 2026-11-25, nathan_t: smithing 86, 1 326 iron bars, nobody sells
/// runite: the static `smith:rune_dagger` gives way to the iron stock.
#[test]
fn the_static_tranche_works_the_bars_the_bot_holds() {
    let held = held_of(&[("iron_bar", 1326)]);
    let pick = smithing_pick(86, &held, &|_| false, None).expect("a pick on the stock");
    assert!(pick.method.starts_with("smith:iron_"), "{}", pick.method);
    assert!(pick.missing.is_empty());
}

/// The previous pick stays while its bars last.
#[test]
fn the_previous_pick_is_kept_while_its_stock_lasts() {
    let held = held_of(&[("iron_bar", 1326), ("steel_bar", 900)]);
    let pick = smithing_pick(86, &held, &|_| false, Some("smith:iron_dagger")).expect("a pick");
    assert_eq!(pick.method, "smith:iron_dagger");
}

/// No stock and no seller of runite bars: another metal in reach.
#[test]
fn a_metal_nobody_sells_is_never_the_static_pick() {
    let sells = |item: &str| item == "mithril_bar";
    let pick = smithing_pick(86, &held_of(&[]), &sells, None).expect("a pick");
    assert!(pick.method.starts_with("smith:mithril_"), "{}", pick.method);
}

/// A seller of the static metal: the static method stands.
#[test]
fn the_static_method_stands_when_its_bars_are_sold() {
    assert!(smithing_pick(86, &held_of(&[]), &|item| item == "runite_bar", None).is_none());
}

mod sweep {
    use super::super::{climb_on_stock, sweep_stale};
    use lifescape_json::{object, str_value, Value};
    use lifescape_planner::{Archetype, GoalKind, Life, Node, NodeKind, NodeStatus, Profile};

    fn stack(name: &str, count: i64) -> Value {
        let obj = lifescape_gamedata::objs_by_name(name).into_iter().next().expect("in the dump");
        object(vec![("id", Value::Int(obj.obj_id as i64)), ("name", str_value(obj.display.unwrap_or(name))), ("count", Value::Int(count))])
    }

    /// nathan_t at smithing 86 with 1 326 iron bars in the bank.
    fn live() -> Value {
        let skills: Vec<Value> = (0u8..23).map(|stat| object(vec![("id", Value::Int(i64::from(stat))), ("xp", Value::Int(0)), ("level", Value::Int(86))])).collect();
        object(vec![("skills", Value::Arr(skills)), ("inv", Value::Arr(Vec::new())), ("bank", Value::Arr(vec![stack("iron_bar", 1326)])), ("worn", Value::Arr(Vec::new()))])
    }

    fn life(chain_status: NodeStatus) -> Life {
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
        ore.status = chain_status;
        let bar = Node::new("n3566", NodeKind::ObtainItems { item: "runite_bar".to_string(), count: 976 }, vec!["n3568".to_string()], 0);
        let mut climb = Node::new("n3551", NodeKind::ReachLevel { skill: "smithing".to_string(), level: 88 }, vec!["n3566".to_string()], 88);
        climb.method = Some("smith:rune_dagger".to_string());
        climb.status = NodeStatus::Pending;
        life.nodes.extend([ore, bar, climb]);
        life
    }

    /// A persisted `smith:rune_dagger` on a bot with iron bars and no
    /// runite seller is dropped on the next pass, its chain closed.
    #[test]
    fn a_persisted_unservable_climb_method_is_dropped() {
        let deps = crate::brain_deps::BrainDeps::with_market(None);
        let mut nathan = life(NodeStatus::Pending);
        let climb = nathan.nodes[2].clone();
        assert!(climb_on_stock(&nathan, &climb, &live(), &deps).is_some_and(|pick| pick.method.starts_with("smith:iron_")));
        assert!(sweep_stale(&mut nathan, &live(), &deps));
        assert_eq!((nathan.nodes[2].status.clone(), nathan.nodes[2].method.clone()), (NodeStatus::Ready, None));
        assert_eq!((nathan.nodes[0].status.clone(), nathan.nodes[1].status.clone()), (NodeStatus::Done, NodeStatus::Done));
    }

    /// Live 15:13 2026-11-25: 8 runite ores held against 968 wanted (and
/// coal in the bank) are no runite tranche; the ore obtain is parked on
/// the book (Active, `market:buy`: no worker): the climb is released.
#[test]
fn a_few_ores_held_do_not_keep_the_runite_method() {
    let deps = crate::brain_deps::BrainDeps::with_market(None);
    let mut nathan = life(NodeStatus::Active);
    nathan.nodes[0].method = Some("market:buy".to_string());
    nathan.nodes[0].kind = NodeKind::ObtainItems { item: "runite_ore".to_string(), count: 968 };
    let skills: Vec<Value> = (0u8..23).map(|stat| object(vec![("id", Value::Int(i64::from(stat))), ("xp", Value::Int(0)), ("level", Value::Int(86))])).collect();
    let bank = vec![stack("iron_bar", 1326), stack("runite_ore", 8), stack("coal", 500)];
    let live = object(vec![("skills", Value::Arr(skills)), ("inv", Value::Arr(Vec::new())), ("bank", Value::Arr(bank)), ("worn", Value::Arr(Vec::new()))]);
    assert!(sweep_stale(&mut nathan, &live, &deps), "released");
    assert_eq!((nathan.nodes[2].status.clone(), nathan.nodes[2].method.clone()), (NodeStatus::Ready, None));
    let climb = nathan.nodes[2].clone();
    assert!(climb_on_stock(&nathan, &climb, &live, &deps).is_some_and(|pick| pick.method.starts_with("smith:iron_")));
}

/// A worker on the chain ends first.
    #[test]
    fn a_chain_with_a_worker_waits_for_it() {
        let deps = crate::brain_deps::BrainDeps::with_market(None);
        let mut nathan = life(NodeStatus::Active);
        assert!(!sweep_stale(&mut nathan, &live(), &deps));
        assert_eq!(nathan.nodes[2].method.as_deref(), Some("smith:rune_dagger"));
    }
}

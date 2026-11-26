//! Standalone curses withdrawn (user 2026-11-25): an existing node that
//! names one is re-resolved, never launched.

use crate::model::{Alternative, Node, NodeKind, NodeStatus};
use crate::spell_methods::{is_retired, withdraw_retired};

fn climb(method: Option<&str>) -> Node {
    let mut node = Node::new("n1", NodeKind::ReachLevel { skill: "magic".to_string(), level: 20 }, Vec::new(), 20);
    node.method = method.map(str::to_string);
    node.status = NodeStatus::Ready;
    node.alternatives.push(Alternative { method: "curse:weaken/cows".to_string(), est_ticks: 100, est_coins: 0 });
    node.alternatives.push(Alternative { method: "fight:magic/wind_strike/cows".to_string(), est_ticks: 100, est_coins: 0 });
    node
}

#[test]
fn only_the_standalone_curses_are_retired() {
    assert!(is_retired("curse:bind/cows") && is_retired("curse:confuse/chickens"));
    assert!(!is_retired("fight:melee/cows") && !is_retired("teleport:varrock_teleport") && !is_retired("bananas:bones"));
}

#[test]
fn a_node_on_a_curse_goes_back_to_pending_without_it() {
    let mut node = climb(Some("curse:weaken/cows"));
    node.blocked_by = Some("curse:weaken/cows".to_string());
    assert!(withdraw_retired(&mut node));
    assert_eq!(node.method, None);
    assert_eq!(node.status, NodeStatus::Pending);
    assert_eq!(node.blocked_by, None);
    assert_eq!(node.alternatives.len(), 1, "the curse alternative left, the fight stays");
    assert!(!withdraw_retired(&mut node), "nothing left to withdraw");
}

#[test]
fn a_node_on_another_method_is_untouched() {
    let mut node = climb(Some("fight:magic/wind_strike/cows"));
    node.alternatives.remove(0);
    assert!(!withdraw_retired(&mut node));
    assert_eq!(node.method.as_deref(), Some("fight:magic/wind_strike/cows"));
    assert_eq!(node.status, NodeStatus::Ready);
}

#[test]
fn a_curse_is_never_feasible() {
    let ctx = crate::expand::ReadyCtx::blind(0.5);
    assert!(!crate::tools::method_feasible("curse:confuse/chickens", &ctx));
}

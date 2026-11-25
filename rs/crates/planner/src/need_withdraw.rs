//! A need that left with its method (live 2026-11-25: ryan_park's magic
//! climb blocked on chaos runes, its input obtain bid them up to 1 713 a
//! unit; the climb re-resolved to a spell that burns none, the bid stayed
//! on the book and filled). An open input obtain whose every waiting node
//! is a level climb whose CURRENT method burns none of the object is no
//! need any more: it leaves as abandoned (cause `need_gone`) and the
//! market sweep (`brain_market::release_orphan_needs`) closes its bid with
//! the same reason, unless another open node still wants the object.
//!
//! Conservative: an obtain nobody waits on (a goal's own), a waiter that is
//! not a climb with a picked method, a method whose consumption is unknown
//! (no rate, no trained skill) all keep the need. Pure: the rate reader
//! and the levels come in as arguments.

use crate::model::{Life, NodeKind, NodeStatus};
use crate::work_rate::RateReader;

/// Cause kept on a withdrawn node (`last_error`) and in the history.
pub const NEED_GONE: &str = "need_gone";

fn open(status: &NodeStatus) -> bool {
    !matches!(status, NodeStatus::Done | NodeStatus::Abandoned)
}

/// True when `method` is known to burn none of `item` at `level`: its
/// trained skill and its rate are known, the rate spends no `item`.
fn burns_none(rate: RateReader, method: &str, level: u8, item: &str) -> bool {
    crate::sizing::trained_skill(method).is_some() && rate(method, level.max(1)).is_some() && crate::sizing::session_need_with(rate, method, level, item).is_none()
}

/// Ids of the open input obtains no climb needs any more (module doc).
pub fn unneeded_inputs(life: &Life, level_of: &dyn Fn(&str) -> u8, rate: RateReader) -> Vec<String> {
    let mut out = Vec::new();
    for node in &life.nodes {
        let NodeKind::ObtainItems { item, .. } = &node.kind else { continue };
        if !open(&node.status) || node.status == NodeStatus::Active || life.active.as_deref() == Some(node.id.as_str()) {
            continue;
        }
        let waiting: Vec<&crate::model::Node> = life.nodes.iter().filter(|other| open(&other.status) && other.deps.contains(&node.id)).collect();
        let gone = !waiting.is_empty()
            && waiting.iter().all(|other| match (&other.kind, other.method.as_deref()) {
                (NodeKind::ReachLevel { skill, .. }, Some(method)) => burns_none(rate, method, level_of(skill), item),
                _ => false,
            });
        if gone {
            out.push(node.id.clone());
        }
    }
    out
}

/// Abandons the unneeded input obtains (`unneeded_inputs`); returns their
/// ids and objects for the log and the history.
pub fn withdraw_unneeded_inputs(life: &mut Life, level_of: &dyn Fn(&str) -> u8, rate: RateReader) -> Vec<(String, String)> {
    let gone = unneeded_inputs(life, level_of, rate);
    let mut out = Vec::new();
    for node in life.nodes.iter_mut().filter(|node| gone.contains(&node.id)) {
        node.status = NodeStatus::Abandoned;
        node.last_error = NEED_GONE.to_string();
        if let NodeKind::ObtainItems { item, .. } = &node.kind {
            out.push((node.id.clone(), item.clone()));
        }
    }
    out
}

#[cfg(test)]
#[path = "need_withdraw_tests.rs"]
mod tests;

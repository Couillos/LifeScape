//! A level climb freed from an input chain nobody can serve (live
//! nathan_t 2026-11-25: smithing 86 -> 88 on `smith:rune_dagger`, its
//! runite bars obtain waiting on a runite ore obtain, neither with a
//! seller, while 1 326 iron bars sat in the bank).
//!
//! The chain between a node and the level climb above it is closed
//! (`Done`, like a partial fill handed over: no cascade, the bids stay on
//! the book), the climb drops its method and waits for a fresh pick, and
//! what its abandonment took down with it comes back.

use crate::model::{Life, NodeKind, NodeStatus};

/// Position of the nearest level climb waiting (transitively) on the node
/// `id`, with the positions of the obtains on the way (the node itself
/// among them). `None`: no climb above it, or the climb is done.
pub fn climb_above(life: &Life, id: &str) -> Option<(usize, Vec<usize>)> {
    let waiting = crate::bans_scope::dependents(life, id);
    let climb = waiting.iter().copied().find(|&at| life.nodes[at].id != id && matches!(life.nodes[at].kind, NodeKind::ReachLevel { .. }) && life.nodes[at].status != NodeStatus::Done)?;
    let chain = below_chain(life, climb, Some(&waiting));
    Some((climb, chain))
}

/// The obtains the climb at `climb` waits on (transitively), not done,
/// limited to `within` when given.
pub fn below_chain(life: &Life, climb: usize, within: Option<&[usize]>) -> Vec<usize> {
    let mut below = vec![climb];
    let mut cursor = 0;
    while cursor < below.len() {
        for dep in &life.nodes[below[cursor]].deps {
            if let Some(at) = life.nodes.iter().position(|node| node.id == *dep) {
                if !below.contains(&at) {
                    below.push(at);
                }
            }
        }
        cursor += 1;
    }
    below.into_iter().filter(|at| *at != climb && within.is_none_or(|set| set.contains(at)) && matches!(life.nodes[*at].kind, NodeKind::ObtainItems { .. }) && life.nodes[*at].status != NodeStatus::Done).collect()
}

/// Closes the `chain` of obtains and releases the `climb` (module doc).
/// The nodes the climb's abandonment cascaded to wait on it again.
/// Returns one line per change.
pub fn release_climb(life: &mut Life, climb: usize, chain: &[usize]) -> Vec<String> {
    let mut changes = Vec::new();
    for &at in chain {
        if life.nodes[at].status != NodeStatus::Done {
            let held = life.nodes[at].progress_current;
            crate::complete_node(life, at, held);
            changes.push(format!("{} closed, its bid stays on the book", life.nodes[at].id));
        }
    }
    crate::retry_uncounted(life, climb);
    let node = &mut life.nodes[climb];
    node.failures = 0;
    node.blocks = 0;
    node.last_error = String::new();
    changes.push(format!("{} released, it picks its method afresh", node.id));
    changes.extend(crate::lifecycle::revive_cascade(life, climb));
    changes.extend(crate::normalize(life));
    changes
}

#[cfg(test)]
#[path = "climb_release_tests.rs"]
mod tests;

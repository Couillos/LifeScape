//! Budget step-down of the gear plan (split from `gear_choice`): every
//! slot starts at its best option; while the expected prices add up to
//! more than the budget, the dearest slot steps down to its next cheaper
//! option (or drops out).

/// Per slot `(already holds a piece, option prices best first)`; the
/// result is the chosen option index of each slot (`None`: dropped).
pub fn step_down(slots: &[(bool, Vec<i64>)], budget: i64) -> Vec<Option<usize>> {
    let mut picks: Vec<Option<usize>> = vec![Some(0); slots.len()];
    let price = |index: usize, at: usize| slots[index].1[at];
    loop {
        let total: i64 = picks.iter().enumerate().filter_map(|(index, pick)| pick.map(|at| price(index, at))).sum();
        if total <= budget {
            break;
        }
        let dearest_of = |only_held: bool| {
            picks
                .iter()
                .enumerate()
                .filter(|(index, pick)| pick.is_some() && (!only_held || slots[*index].0))
                .filter_map(|(index, pick)| pick.map(|at| (index, price(index, at))))
                .max_by(|left, right| left.1.cmp(&right.1).then_with(|| right.0.cmp(&left.0)))
                .map(|(index, _)| index)
        };
        let Some(dearest) = dearest_of(false) else { break };
        // A complete set first (user 2026-11-14): an empty slot about to
        // drop its last (cheapest) piece keeps it while an upgrade of an
        // owned slot can still step down or drop instead.
        let last = picks[dearest].is_some_and(|at| at + 1 >= slots[dearest].1.len());
        let index = if last && !slots[dearest].0 { dearest_of(true).unwrap_or(dearest) } else { dearest };
        picks[index] = picks[index].and_then(|at| (at + 1 < slots[index].1.len()).then_some(at + 1));
    }
    picks
}

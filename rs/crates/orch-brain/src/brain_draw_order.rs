#![forbid(unsafe_code)]
//! The order of a goal draw (user 2026-11-24, « oui »; standing rule
//! 2026-11-22 « hors de question sinon les bots vont se mettre à travailler
//! pour le marché plutôt que pour leur xp »): the AMBITION MILESTONE IS
//! DRAWN FIRST. The market (bid answers, alchemy of a non-alchemist) is
//! consulted only when the ambition cannot be worked now: no drawable
//! milestone (every open one banned or cooled, none at all), or the
//! milestone set aside waiting on a buy (`whole`, `brain_wait_answer`).
//!
//! Order of a boundary draw, `answered_first`:
//! 1. the spend goal, if `spend_goal::may_draw` (never twice in a row: the
//!    goal after a spend goal is the ambition's), so the sequence is
//!    milestone goal, at most one spend goal, milestone goal...;
//! 2. the drawable milestone;
//! 3. the market answer (bid, then alchemy), then the planner's own result
//!    (side goal when every milestone is banned).
//!
//! `market_first` (the set-aside whole-market draw, the alchemist, a
//! quoting market maker) keeps the old order: market, then spend, then the
//! planner. The closures are lazy: a bid answer posts claims on the board,
//! so the market is never weighed when the milestone is drawn.

/// The answer drawn before the planner's own result, `None` when the
/// planner draws (see the module doc).
pub(crate) fn answered_first<T>(market_first: bool, spend: &dyn Fn() -> Option<T>, milestone: &dyn Fn() -> Option<T>, market: &dyn Fn() -> Option<T>) -> Option<T> {
    if market_first {
        return market().or_else(spend);
    }
    spend().or_else(milestone).or_else(market)
}


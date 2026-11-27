//! Goal succession in the brain: a finished graph draws the next goal, a
//! stuck graph records why and bans the goal's skills for
//! `SKILL_BAN_TICKS` only (user decision 2026-11-13: never for life).
//! Every ban is logged with its cause (root node, class, last error) and
//! written to the history (`stuck:<skill>@<ticks>:<cause>`); its expiry is
//! logged once (`unban:<skill>`). Old `stuck:<skills>` entries carry no
//! tick and count as expired. With every skill banned the bot waits; each
//! pass retries the draw, so a ban expiry alone brings it back.
//!
//! The pure decisions live in the planner (`goals::draw_goal_origin`, the
//! single goal-drawing entry point, `bans` and `ambition`); this file only
//! stamps, logs and appends. Goals come from the life's ambition
//! (`brain_ambition`): each drawn goal records `goal: next:<label>` and
//! `life.goal_origin` (its milestone); the plain lowest-skill draw serves
//! only the explicit `generalist` ambition.

#![forbid(unsafe_code)]

use lifescape_json::Value;
use lifescape_planner::{
    ban_entry, ban_states, goal_closed, mark_drawn, goal_skills, stuck_cause, unban_entry, BanState, GoalKind,
    Life, NoGoal, StuckCause, DONE_TAG, SIDE_PREFIX, SKILL_BAN_TICKS,
};

use crate::brain::push_history;
use crate::brain_ambition::GoalEnd;

/// History tag of a drawn goal (`goal: next:<label>`).
pub const NEXT_TAG: &str = "next:";

/// Live level of one skill from the snapshot (`skills: [{id, level}]`).
pub fn live_level(live: &Value, skill: &str) -> u8 {
    let Some(stat) = lifescape_sdk::provenance::skill_id(skill) else { return 1 };
    live.get("skills")
        .as_arr()
        .and_then(|rows| rows.iter().find(|row| row.get("id").as_i64() == Some(stat as i64)).and_then(|row| row.get("level").as_i64()))
        .map(|level| level.clamp(1, 99) as u8)
        .unwrap_or(1)
}

fn goal_label(goal: &GoalKind) -> String {
    match goal {
        GoalKind::MaxSkills { skills, level } => format!("{} {level}", skills.join(",")),
        GoalKind::Produce { item, count } => format!("produce {item} {count}"),
        GoalKind::EquipBest { style } => format!("equip {style}"),
        GoalKind::MakeMarket => "market maker".to_string(),
        other => format!("{other:?}"),
    }
}

/// Ticks elapsed since a history stamp (unix seconds), with the daemon's
/// measured tick length (60 ms dev, 600 ms prod).
fn ticks_since(stamp: i64) -> u64 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|span| span.as_secs() as i64).unwrap_or(0);
    crate::brain_stuck::seconds_to_ticks(now - stamp)
}

/// Close the current goal once: `done:<skills>`, or one ban per trained
/// skill (stuck), each logged with its cause; then fold the close into
/// the goal's milestone (`brain_ambition::after_close`): a goal stuck on
/// a market shortfall (a buy left unfilled or refused) bans nothing and
/// never counts a milestone block (decision D3, user 2026-11-19).
pub(crate) fn close_goal(life: &mut Life, live: &Value, stuck: bool, deps: &crate::brain_deps::BrainDeps) {
    // A3: an equip goal stuck on gear nobody makes waits (no block, no ban).
    let unmade = if stuck { crate::brain_gear::unmade_equip_piece(life, live, deps) } else { None };
    let shortfall = close_goal_history(life, stuck, unmade.is_some());
    let end = match (stuck, shortfall, unmade) {
        (false, _, _) => GoalEnd::Done,
        (true, _, Some(item)) => GoalEnd::UnmadeGear(item),
        (true, true, None) => GoalEnd::MarketShortfall,
        (true, false, None) => GoalEnd::Stuck,
    };
    crate::brain_ambition::after_close(life, end);
}

/// Writes the close into the history; true when a stuck goal's cause is
/// a market shortfall (`lifescape_planner::market_shortfall`).
fn close_goal_history(life: &mut Life, stuck: bool, unmade_gear: bool) -> bool {
    let mut skills = goal_skills(&life.goal);
    if !stuck {
        push_history(life, "goal", &format!("{DONE_TAG}{}", skills.join(",")));
        return false;
    }
    let cause = stuck_cause(life).unwrap_or(StuckCause {
        node: "?".to_string(),
        class: "graph stuck".to_string(),
        last_error: "no abandoned node found".to_string(),
    });
    let shortfall = lifescape_planner::market_shortfall(&cause.last_error) || unmade_gear;
    // A quest that failed for good cools as a quest, never as the skills
    // of the goal waiting on it (user rule 2026-11-14: Rune Mysteries
    // banned mining on bh99tw2f): its nodes wait out the cooldown
    // (`brain_quest_gate::cooled_waits`), the goal is redrawn.
    if let Some(quest) = lifescape_planner::node_quest(life, &cause.node) {
        crate::logln!("brain {}: quest {quest} cooling {SKILL_BAN_TICKS} ticks, no skill banned: {}", life.account, cause.describe());
        push_history(life, "goal", &ban_entry(&lifescape_planner::quest_ban_key(&quest), SKILL_BAN_TICKS, &cause));
        return shortfall;
    }
    // The failed item takes its dependency subtree down (user decision
    // 2026-11-13): every skill that needs it, not only the goal's (a
    // failed bronze axe bans woodcutting and the firemaking that burns
    // its logs). The market rescue ran first (`brain_rescue`).
    for skill in lifescape_planner::banned_scope(life, &cause.node) {
        if !skills.contains(&skill) {
            skills.push(skill);
        }
    }
    // An equipment step is a side purchase: its failure (an unfilled bid
    // on a piece nobody sells) never bans the goal's skills (live
    // 2026-11-14: black_med_helm and black_kiteshield bids banned cooking
    // and strength). The gear plan cools the piece down instead.
    if lifescape_planner::gear_ladder::gear_subtree(life).contains(&cause.node) {
        skills.clear();
    }
    // A buy the market did not fill or refused is the market's shortfall,
    // never the bot's failure at a skill (user 2026-11-19).
    if shortfall {
        skills.clear();
    }
    // Missing inputs, an idle graph: a supply state, never the bot's
    // failure at a skill (user 2026-11-22: "les competences interdites
    // sont tres graves").
    if cause.is_supply() {
        skills.clear();
    }
    if skills.is_empty() {
        lifescape_orch_core::incident::report(lifescape_orch_core::incident::BrainIncident::goal_stuck(&life.account, &goal_label(&life.goal), &cause.describe()));
        push_history(life, "goal", &ban_entry("", 0, &cause));
        return shortfall;
    }
    for skill in &skills {
        lifescape_orch_core::incident::report(lifescape_orch_core::incident::BrainIncident::skill_banned(&life.account, skill, SKILL_BAN_TICKS as i64, &cause.class, &cause.node, &cause.last_error));
        push_history(life, "goal", &ban_entry(skill, SKILL_BAN_TICKS, &cause));
    }
    false
}

/// Note every ban that ran out (one log line and one `unban:` entry per
/// skill). Returns true when the history changed.
pub(crate) fn note_expired_bans(life: &mut Life) -> bool {
    let mut changed = false;
    for (skill, state) in ban_states(&life.history, &ticks_since) {
        if let BanState::Expired { cause, legacy } = state {
            if legacy {
                crate::logln!("brain {}: skill {skill} ban lifted (old entry without tick counts as expired: {cause})", life.account);
            } else {
                crate::logln!("brain {}: skill {skill} ban expired after {SKILL_BAN_TICKS} ticks (was: {cause})", life.account);
            }
            push_history(life, "goal", &unban_entry(&skill));
            changed = true;
        }
    }
    // A ban caused by a quest the bot has since finished lifts at once
    // (runecraft and mining banned on Rune Mysteries, 2026-11-14).
    let done = crate::brain_rescue::quests_done(life);
    for skill in lifescape_planner::quest_lifted_bans(&life.history, &ticks_since, &done) {
        crate::logln!("brain {}: skill {skill} ban lifted: its quest is complete ({})", life.account, done.join(","));
        push_history(life, "goal", &unban_entry(&skill));
        changed = true;
    }
    // Bans recorded for a supply cause (missing inputs, idle graph) lift
    // at once: they were never a failure of the skill (2026-11-22).
    for skill in lifescape_planner::supply_lifted_bans(&life.history, &ticks_since) {
        crate::logln!("brain {}: skill {skill} ban lifted: its cause was a supply state, not a skill failure", life.account);
        push_history(life, "goal", &unban_entry(&skill));
        changed = true;
    }
    changed
}

/// Last "nothing drawable" reason logged per account (one line per
/// change, not one per pass).
fn last_wait() -> &'static std::sync::Mutex<std::collections::HashMap<String, String>> {
    static TABLE: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, String>>> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}

/// Draw and append the next goal for a closed one (expired bans noted,
/// milestones refreshed first). Returns the new goal's label, or `None`
/// while nothing is drawable (typed reason logged once per change).
pub(crate) fn draw_next(life: &mut Life, live: &Value, deps: &crate::brain_deps::BrainDeps) -> Option<String> {
    draw_next_with(life, live, false, deps)
}

/// `draw_next`, the answer weighed over the whole market when `whole`
/// (the ambition goal set aside while it waits on a buy,
/// `brain_wait_answer`).
pub(crate) fn draw_next_with(life: &mut Life, live: &Value, whole: bool, deps: &crate::brain_deps::BrainDeps) -> Option<String> {
    // The previous lot's claim on the order board ends with its goal,
    // its purchases and its engaged seats too.
    crate::market_claims::release(&life.account);
    crate::site_crowd::disengage(&life.account);
    note_expired_bans(life);
    // A quoting market maker keeps its post (plan Q6): no ambition pass,
    // no bid answered, no alchemy, the draw returns `MakeMarket`.
    let quoting = lifescape_planner::quoting(life);
    if !quoting {
        crate::brain_ambition::before_draw(life, live, deps);
    }
    let level_of = |skill: &str| live_level(live, skill);
    // Ambition before market (user 2026-11-24, « oui »; standing rule
    // 2026-11-22): the milestone is drawn FIRST. A public bid the bot can
    // make (`brain_bids`, `planner::bid_response`, only in its own trade
    // `planner::bid_trade`) or an alchemy lot (`brain_alch`) is answered
    // only when the ambition cannot be worked now: the milestone set aside
    // waiting on a buy (`whole`), every open milestone banned or cooled,
    // or no drawable milestone (generalist, overall, no ambition).
    // The alchemist (operator, 2026-11-18) answers no bid: its alchemy
    // first, else the planner's money that funds its buys.
    let alcher = lifescape_planner::is_alcher(life);
    // The set-aside milestone's resource is in hand (`ambition_reserve`):
    // no market answer, the milestone is drawn (ambition before market).
    let owed = crate::brain_wait_answer::in_hand(life, live).is_some();
    // A milestone none of whose ways launches now (quarantine, this bot's
    // cooldowns) is skipped for the next one (tour 3 point 5).
    let quarantined = crate::method_health::quarantined();
    let sick = |method: &str| quarantined.iter().any(|known| known == method);
    // Market answers, lazy: a bid answer posts its claim on the board.
    let market_answer = |life: &Life| {
        (!quoting && !alcher && !owed)
            .then(|| crate::brain_bids::bid_goal_in(life, live, whole, deps))
            .flatten()
            // Alchemy (2026-11-14): a stock that alchs for more than it sells,
            // runes in hand, worth the bot's time like a bid.
            .or_else(|| (!owed).then(|| crate::brain_alch::alch_goal_for(life, live, deps)).flatten())
    };
    // Wealth into skill (`brain_spend`, user 2026-11-24): the ambition
    // is funded first, the surplus buys a climb in a consumer skill;
    // a goal boundary, never mid-milestone, one at a time
    // (`spend_goal::may_draw`: the goal after a spend goal is the
    // ambition's). It keeps its slot ahead of the milestone draw.
    let spend_answer = |life: &Life| (!quoting && !alcher && !owed).then(|| crate::brain_spend::spend_goal_for(life, live, deps)).flatten();
    let held_of = |item: &str| crate::brain_ambition::live_count(live, item);
    let planned = || lifescape_planner::draw_goal_origin_held(life, &level_of, &ticks_since, &sick, &held_of);
    // An equip milestone set aside on a buy nobody fills
    // (`planner::equip_buy_wait`, user 2026-11-26) is skipped by `planned`: the
    // set-aside draw then weighs the ambition's next milestone BEFORE the
    // market (the market answer stays the fallback, whole market).
    let ambition_first = whole && !lifescape_planner::equip_buy_wait::waiting_keys(life, &held_of).is_empty();
    // The overall bot (user 2026-11-24) weighs the direct climb, the spend
    // goal and the market in one currency, highscore progress per tick
    // (`brain_overall`): the milestone order below is for the others.
    let overall = !whole && !alcher && !quoting && crate::brain_overall::is_overall(life);
    let answered = if overall {
        crate::brain_overall::draw_goal(life, live, deps)
    } else {
        crate::brain_draw_order::answered_first(
            (whole && !ambition_first) || alcher || quoting,
            &|| spend_answer(life),
            &|| match planned() {
                Ok((goal, Some(origin))) => Some((goal, origin)),
                _ => None,
            },
            &|| market_answer(life),
        )
    }
    .map(|(goal, origin)| (goal, Some(origin)));
    let drawn = match answered.map(Ok).unwrap_or_else(planned) {
        // No idle bot (D-SIDE): every open milestone banned draws a
        // temporary side goal, the ambition and its milestones untouched;
        // the next draw returns to the ambition once a milestone is free.
        Err(NoGoal::MilestonesBanned(skills)) => match side_goal_for(life, live, &skills, deps) {
            Some((goal, origin)) => {
                let why = if skills.is_empty() { "every open milestone cools".to_string() } else { format!("{} banned", skills.join(",")) };
                crate::logln!("brain {}: side goal {} while {why}", life.account, goal_label(&goal));
                Ok((goal, Some(origin)))
            }
            None => Err(NoGoal::MilestonesBanned(skills)),
        },
        other => other,
    };
    let (next, origin) = match drawn {
        Ok(drawn) => drawn,
        Err(reason) => {
            let text = reason.describe();
            let mut table = last_wait().lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            if table.get(&life.account) != Some(&text) {
                crate::logln!("brain {}: no goal drawn: {text}", life.account);
                table.insert(life.account.clone(), text);
            }
            return None;
        }
    };
    last_wait().lock().unwrap_or_else(|poisoned| poisoned.into_inner()).remove(&life.account);
    let label = goal_label(&next);
    let profile = life.profile.clone();
    // A production quota counts from the stock held now (never credited
    // with what the bot already had), its usable part: units locked by
    // the bot's own listings are not checked by the fill (b3gybcev).
    let locks = crate::brain_locks::locked_items_in(deps.market.as_deref(), &life.account);
    let held_of = |item: &str| crate::brain_locks::free_count(crate::brain_ambition::live_count(live, item), crate::brain_locks::locked_in(&locks, item));
    // R7: tranches sized on the measured yields, nothing of a static
    // method filed ahead where the training guide will choose.
    let view = crate::brain_plan_read::BotView::of(life);
    crate::brain_plan_read::with_plan_read(&view, live, |read| lifescape_planner::append_goal_with(life, next, &profile, &level_of, &held_of, read), deps);
    mark_drawn(life, origin.as_deref());
    let label = match origin.as_deref() {
        Some(side)
            if side.starts_with(SIDE_PREFIX)
                || side.starts_with(lifescape_planner::bid_response::BID_PREFIX)
                || side.starts_with(crate::brain_alch::ALCH_PREFIX)
                || side.starts_with(lifescape_planner::spend_goal::SPEND_PREFIX)
                || side == lifescape_planner::overall_goal::CLIMB_ORIGIN =>
        {
            format!("{label} ({side})")
        }
        Some(milestone_id) => {
            crate::logln!("brain {}: goal {label} from milestone {milestone_id}", life.account);
            label
        }
        None => label,
    };
    // Opens the new goal in the history (`goal_closed` reads false), so
    // a goal met at once is closed before the next draw.
    push_history(life, "goal", &format!("{NEXT_TAG}{label}"));
    // An overall bot's money goal (`brain_overall`): its tag follows the
    // goal's entry, the review reads it.
    if let Some(tag) = crate::brain_overall::take_money_tag(&life.account) {
        push_history(life, "goal", &tag);
    }
    // A bid answer weighed with the ambition's open milestones only
    // (`bid_reach`, 2026-11-20): never given back as an old-rule answer.
    if origin.as_deref().is_some_and(|side| side.starts_with(lifescape_planner::bid_response::BID_PREFIX)) {
        push_history(life, "goal", lifescape_planner::bid_reach::PLANNED_RULE_TAG);
    }
    Some(label)
}

/// The side goal of a bot whose open milestones are all banned (D-SIDE):
/// the best paying demand it makes with a free skill, else money.
fn side_goal_for(life: &Life, live: &Value, banned: &[String], deps: &crate::brain_deps::BrainDeps) -> Option<(GoalKind, String)> {
    let level_of = |skill: &str| live_level(live, skill);
    // Held OR listed: stock on the market already answers a bid.
    let held_of = |item: &str| crate::brain_ambition::live_count(live, item);
    let demand = if life.profile.ironman { Vec::new() } else { crate::market_demand::demand_items(&crate::market_demand::signals_for(&life.account, deps)) };
    // A demand none of whose legs launches now (quarantine, this bot's
    // cooldowns) is never drawn (plan P2).
    let quarantined = crate::method_health::quarantined();
    let cooled = crate::brain_cool::active(life);
    let sick = |method: &str| quarantined.iter().any(|known| known == method) || lifescape_planner::cooldown::method_cooled(&cooled, method);
    // Only a demand that pays for the bot's time (A1 value comparison).
    let paying = crate::brain_serve_value::paying_demand(life, live, &demand, deps);
    let pays = |wanted: &lifescape_planner::ambition_catalog::DemandItem| paying.contains(&wanted.item);
    lifescape_planner::side_goal_with(&level_of, banned, &demand, &held_of, life.profile.ironman, &sick, &pays)
}

/// Close the current goal (done or stuck) and append the next one.
/// Returns the new goal's label, or `None` when nothing is left.
pub(crate) fn succeed_goal(life: &mut Life, live: &Value, stuck: bool, deps: &crate::brain_deps::BrainDeps) -> Option<String> {
    close_goal(life, live, stuck, deps);
    draw_next(life, live, deps)
}

/// A goal closed earlier with nothing drawable then: retry the draw (a
/// ban may have expired). Returns (label of the new goal, life changed).
pub(crate) fn redraw(life: &mut Life, live: &Value, deps: &crate::brain_deps::BrainDeps) -> (Option<String>, bool) {
    if !goal_closed(&life.history) {
        return (None, false);
    }
    let before = life.history.len();
    let ambition_before = life.ambition.clone();
    let drawn = draw_next(life, live, deps);
    let changed = drawn.is_some() || life.history.len() != before || life.ambition != ambition_before;
    (drawn, changed)
}

#[cfg(test)]
mod tests {
    use super::{live_level, redraw, succeed_goal};
    use lifescape_json::{object, Value};
    use lifescape_planner::{
        new_ambition, Archetype, BotNow, GoalKind, HistoryEntry, Life, MilestoneStatus, Node, NodeKind, NodeStatus, Profile, Stamp, GENERALIST, STUCK_TAG,
    };

    fn live(levels: &[(i64, i64)]) -> Value {
        object(vec![(
            "skills",
            Value::Arr(levels.iter().map(|(id, level)| object(vec![("id", Value::Int(*id)), ("level", Value::Int(*level))])).collect()),
        )])
    }

    fn life_with(goal: GoalKind) -> Life {
        Life {
            schema: 1,
            account: "b0".to_string(),
            created_at: 0,
            seed: 0,
            profile: Profile::new(false, 0.5, 0.5, 0, Archetype::Producer),
            goal,
            nodes: Vec::new(),
            engagement: None,
            active: None,
            history: Vec::new(),
            // The explicit generalist keeps the plain lowest-skill draw.
            ambition: new_ambition(GENERALIST, "operator", &BotNow { level_of: &|_| 1, coins: 0, held: &|_| 0 }, 0, &[], Stamp { tick: 0, secs: 0 }).ok(),
            goal_origin: None,
            memory: Default::default(),
        }
    }

    /// An ambitious bot draws its next milestone, linked by
    /// `goal_origin`; a done quota closes its milestone; no ambition
    /// draws nothing (never a silent lowest-skill fallback).
    #[test]
    fn goals_follow_the_ambition_milestones() {
        let deps = &crate::brain_deps::BrainDeps::live();
        let mut smith = life_with(GoalKind::MaxSkills { skills: vec!["mining".to_string()], level: 5 });
        // Drawn now: the optional change stays throttled (no fleet read).
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|span| span.as_secs() as i64).unwrap_or(0);
        smith.ambition = new_ambition("smith", "coverage:smithing", &BotNow { level_of: &|_| 1, coins: 0, held: &|_| 0 }, 3, &[], Stamp { tick: 0, secs: now }).ok();
        // Computed smith ladder: smithing rungs from 10 (mining comes as
        // the ore sub-tasks need it).
        let snapshot = live(&[(14, 12)]);
        let label = succeed_goal(&mut smith, &snapshot, false, deps).expect("a goal");
        assert_eq!(label, "smithing 10", "the first rung");
        let origin = smith.goal_origin.clone().expect("linked");
        let ambition = smith.ambition.as_ref().expect("smith");
        assert_eq!(ambition.milestones.iter().find(|stone| stone.id == origin).map(|stone| stone.status), Some(MilestoneStatus::Active));
        assert!(smith.history.iter().any(|entry| entry.outcome == "next:smithing 10"));
        // Skip to the quota: smithing 10 met, the bronze quota is drawn.
        let label = succeed_goal(&mut smith, &live(&[(14, 12), (13, 10)]), false, deps).expect("the quota");
        assert!(label.starts_with("produce bronze_"), "got {label}");
        assert!(matches!(smith.goal, GoalKind::Produce { count, .. } if count >= 10), "{:?}", smith.goal);
        let quota = smith.goal_origin.clone().expect("quota link");
        succeed_goal(&mut smith, &live(&[(14, 12), (13, 10)]), false, deps).expect("next");
        let done = smith.ambition.as_ref().and_then(|ambition| ambition.milestones.iter().find(|stone| stone.id == quota).cloned()).expect("quota");
        assert_eq!(done.status, MilestoneStatus::Done);
        let mut bare = life_with(GoalKind::MaxSkills { skills: vec!["mining".to_string()], level: 5 });
        bare.ambition = None;
        assert_eq!(succeed_goal(&mut bare, &snapshot, false, deps), None, "no ambition, no goal");
    }

    #[test]
    fn done_woodcutter_moves_on_and_a_banned_fisher_never_redraws_fishing() {
        let deps = &crate::brain_deps::BrainDeps::live();
        let snapshot = live(&[(8, 17), (14, 16), (10, 5)]);
        assert_eq!(live_level(&snapshot, "woodcutting"), 17);
        let mut woodcutter = life_with(GoalKind::MaxSkills { skills: vec!["woodcutting".to_string()], level: 15 });
        let label = succeed_goal(&mut woodcutter, &snapshot, false, deps).expect("a next goal");
        assert!(!label.starts_with("woodcutting"), "the lowest skill, not the one just done, got {label}");
        assert!(!woodcutter.nodes.is_empty(), "the new goal brings nodes");
        let mut fisher = life_with(GoalKind::MaxSkills { skills: vec!["fishing".to_string()], level: 10 });
        for _ in 0..5 {
            // A real failure of the skill's own run (3 failures): the ban cause.
            let mut failed = Node::new("n1", NodeKind::ReachLevel { skill: "fishing".to_string(), level: 10 }, Vec::new(), 10);
            failed.status = NodeStatus::Abandoned;
            failed.failures = 3;
            failed.last_error = "Failed: net never landed".to_string();
            fisher.nodes = vec![failed];
            fisher.history.push(HistoryEntry { node: "n1".to_string(), started: 0, ended: 0, outcome: "abandoned".to_string() });
            let label = succeed_goal(&mut fisher, &live(&[]), true, deps).unwrap_or_default();
            assert!(!label.starts_with("fishing"), "a banned skill is not redrawn while banned, got {label}");
            fisher.goal = GoalKind::MaxSkills { skills: vec!["fishing".to_string()], level: 10 };
        }
        let ban = fisher.history.iter().find(|entry| entry.outcome.starts_with("stuck:fishing@6000:")).expect("typed ban entry");
        assert!(ban.outcome.contains("3 failures"), "the cause rides in the entry, got {}", ban.outcome);
    }

    /// A stuck graph with no failed node (idle, waiting on supply) bans no
    /// skill (user 2026-11-22).
    #[test]
    fn an_idle_stuck_graph_bans_no_skill() {
        let deps = &crate::brain_deps::BrainDeps::live();
        let mut fisher = life_with(GoalKind::MaxSkills { skills: vec!["fishing".to_string()], level: 10 });
        super::close_goal(&mut fisher, &live(&[]), true, deps);
        assert!(!fisher.history.iter().any(|entry| entry.outcome.starts_with("stuck:fishing@6000")), "no ban: {:?}", fisher.history);
    }

    /// The new goal climbs from the live level (attack 45 -> one tranche).
    #[test]
    fn the_next_goal_climbs_from_the_live_level() {
        let deps = &crate::brain_deps::BrainDeps::live();
        let mut life = life_with(GoalKind::MaxSkills { skills: vec!["woodcutting".to_string()], level: 15 });
        // Every skill high except attack at 45: attack 55 is drawn.
        let snapshot = live(&[(0, 45), (1, 60), (2, 60), (7, 60), (8, 60), (10, 60), (11, 60), (14, 60)]);
        let label = succeed_goal(&mut life, &snapshot, false, deps).expect("a goal");
        assert_eq!(label, "attack 55");
        let climbs: Vec<u8> = life.nodes.iter().filter_map(|node| match node.kind {
            NodeKind::ReachLevel { level, .. } => Some(level),
            _ => None,
        }).collect();
        assert_eq!(climbs, vec![55], "one tranche 45 -> 55");
    }

    /// Live 2026-11-13: "every open milestone trains a banned skill
    /// (cooking,woodcutting)" left the bot idle until the bans ran out. A
    /// side goal keeps it working (money here: no market in tests), the
    /// ambition and its milestones untouched, origin `side:`.
    #[test]
    fn banned_milestones_draw_a_side_goal() {
        let deps = &crate::brain_deps::BrainDeps::live();
        let mut cook = life_with(GoalKind::MaxSkills { skills: vec!["cooking".to_string()], level: 5 });
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|span| span.as_secs() as i64).unwrap_or(0);
        cook.ambition = new_ambition("cook", "coverage:cooking", &BotNow { level_of: &|_| 1, coins: 0, held: &|_| 0 }, 3, &[], Stamp { tick: 0, secs: now }).ok();
        let cause = lifescape_planner::StuckCause { node: "n1".to_string(), class: "3 failures".to_string(), last_error: "x".to_string() };
        for skill in ["cooking", "fishing"] {
            cook.history.push(HistoryEntry { node: "goal".to_string(), started: now, ended: now, outcome: lifescape_planner::ban_entry(skill, 6000, &cause) });
        }
        let before = cook.ambition.clone();
        let label = super::draw_next(&mut cook, &live(&[]), deps).expect("a side goal, never idle");
        assert_eq!(cook.goal, GoalKind::MakeMoney, "{label}");
        assert_eq!(cook.goal_origin.as_deref(), Some("side:money"));
        let stones = |life: &Life| life.ambition.as_ref().map(|ambition| ambition.milestones.iter().map(|stone| (stone.id.clone(), stone.status)).collect::<Vec<_>>());
        assert_eq!(stones(&cook), before.as_ref().map(|ambition| ambition.milestones.iter().map(|stone| (stone.id.clone(), stone.status)).collect::<Vec<_>>()), "milestones untouched");
        assert!(cook.history.iter().any(|entry| entry.outcome.starts_with("next:") && entry.outcome.contains("side")), "{:?}", cook.history);
    }

    #[test]
    fn money_goals_restart_their_engagement() {
        let deps = &crate::brain_deps::BrainDeps::live();
        let mut rich = life_with(GoalKind::GetRich);
        succeed_goal(&mut rich, &live(&[]), false, deps).expect("money goes on");
        assert!(matches!(rich.goal, GoalKind::GetRich));
    }

    /// The 12 idle bots (`graph: final`, every skill in an old
    /// `stuck:<skills>` entry): the redraw lifts the legacy bans (one
    /// `unban:` per skill) and gives them a goal again.
    #[test]
    fn legacy_banned_bots_get_a_goal_again() {
        let deps = &crate::brain_deps::BrainDeps::live();
        let mut life = life_with(GoalKind::MaxSkills { skills: vec!["strength".to_string()], level: 30 });
        let mut done = Node::new("n1", NodeKind::ReachLevel { skill: "strength".to_string(), level: 30 }, Vec::new(), 30);
        done.status = NodeStatus::Done;
        life.nodes.push(done);
        let every = lifescape_planner::TRAINABLE.join(",");
        life.history = vec![
            HistoryEntry { node: "goal".to_string(), started: 0, ended: 0, outcome: format!("{STUCK_TAG}{every}") },
            HistoryEntry { node: "graph".to_string(), started: 0, ended: 0, outcome: "final".to_string() },
        ];
        let (drawn, changed) = redraw(&mut life, &live(&[]), deps);
        assert!(drawn.is_some() && changed, "a goal again");
        let lifted = life.history.iter().filter(|entry| entry.outcome.starts_with("unban:")).count();
        assert_eq!(lifted, lifescape_planner::TRAINABLE.len(), "one noted expiry per skill");
        let (again, changed) = redraw(&mut life, &live(&[]), deps);
        assert!(again.is_none() && !changed, "an open goal is never redrawn");
    }

    /// Live 2026-11-14 (bh99tw2f): Rune Mysteries failed three times and
    /// banned mining (the essence quota's skill). A failed quest bans no
    /// skill: the quest itself cools, its next node waits it out.
    #[test]
    fn a_stuck_quest_cools_and_bans_no_skill() {
        let mut life = life_with(GoalKind::Produce { item: "blankrune".to_string(), count: 200 });
        let mut quota = Node::new("n415", NodeKind::ObtainItems { item: "blankrune".to_string(), count: 200 }, vec!["n416".to_string()], 200);
        quota.method = Some("gather:mining/blankrune".to_string());
        quota.status = NodeStatus::Abandoned;
        quota.last_error = "dependency n416 abandoned".to_string();
        let mut quest = Node::new("n416", NodeKind::CompleteQuest { quest: "runemysteries".to_string() }, Vec::new(), 1);
        quest.status = NodeStatus::Abandoned;
        quest.failures = 3;
        quest.last_error = "Failed: rune mysteries: no air talisman".to_string();
        life.nodes = vec![quota, quest];
        life.history.push(HistoryEntry { node: "n416".to_string(), started: 0, ended: 0, outcome: "abandoned".to_string() });
        super::close_goal_history(&mut life, true, false);
        let fresh = |_: i64| 0u64;
        let banned = lifescape_planner::banned_skills(&life.history, &fresh);
        assert_eq!(banned, vec!["quest:runemysteries".to_string()], "no skill, the quest cools");
        assert_eq!(lifescape_planner::cooled_quests(&life.history, &fresh), vec!["runemysteries".to_string()]);
        assert!(lifescape_planner::goal_closed(&life.history), "the goal is closed once");
    }

    /// D3 (user 2026-11-19, plan-equilibre step 6): a buy the market did
    /// not fill, or refused, is the market's shortfall, never a milestone
    /// block (49 transformation ambitions redrawn in 24 h after « blocked
    /// 3 times »); any other failure still counts one.
    #[test]
    fn a_market_shortfall_is_no_milestone_block() {
        let deps = &crate::brain_deps::BrainDeps::live();
        let cases = [
            ("market order for 5 iron_bar unfilled after 6000 ticks (held 0, 0 cancelled)", 0),
            ("market rejected: buyer holds 3 free coins, the raise needs 9", 0),
            ("Failed: no anvil in reach", 1),
        ];
        for (last_error, blocks) in cases {
            let mut smith = life_with(GoalKind::Produce { item: "iron_dagger".to_string(), count: 10 });
            smith.ambition = new_ambition("smith", "random", &BotNow { level_of: &|_| 1, coins: 0, held: &|_| 0 }, 3, &[], Stamp { tick: 0, secs: 0 }).ok();
            let origin = smith.ambition.as_ref().and_then(|ambition| lifescape_planner::next_milestone(ambition, &[])).map(|stone| stone.id.clone()).expect("a milestone");
            lifescape_planner::mark_drawn(&mut smith, Some(&origin));
            let mut buy = Node::new("n1", NodeKind::ObtainItems { item: "iron_bar".to_string(), count: 5 }, Vec::new(), 5);
            buy.status = NodeStatus::Abandoned;
            buy.failures = 3;
            buy.last_error = last_error.to_string();
            smith.nodes = vec![buy];
            smith.history.push(HistoryEntry { node: "n1".to_string(), started: 0, ended: 0, outcome: "abandoned".to_string() });
            super::close_goal(&mut smith, &live(&[]), true, deps);
            let stone = smith.ambition.as_ref().and_then(|ambition| ambition.milestones.iter().find(|stone| stone.id == origin)).cloned().expect("milestone kept");
            assert_eq!(stone.blocked_count, blocks, "{last_error}: {stone:?}");
            assert_eq!(stone.status == MilestoneStatus::Blocked, blocks > 0, "{last_error}: {stone:?}");
            assert!(lifescape_planner::goal_closed(&smith.history), "{last_error}: the goal is closed once");
        }
    }

    /// A2 (user 2026-11-21): a milestone stuck three times is set aside,
    /// the ambition is kept (no redraw, no revision) and the next draw
    /// takes the next milestone.
    #[test]
    fn a_milestone_blocked_three_times_is_set_aside_not_redrawn() {
        let deps = &crate::brain_deps::BrainDeps::live();
        let mut smith = life_with(GoalKind::Produce { item: "iron_dagger".to_string(), count: 10 });
        smith.ambition = new_ambition("smith", "random", &BotNow { level_of: &|_| 1, coins: 0, held: &|_| 0 }, 3, &[], Stamp { tick: 0, secs: 0 }).ok();
        let first = smith.ambition.as_ref().and_then(|ambition| lifescape_planner::next_milestone(ambition, &[])).map(|stone| stone.id.clone()).expect("a milestone");
        for _ in 0..lifescape_planner::MILESTONE_MAX_BLOCKS {
            lifescape_planner::mark_drawn(&mut smith, Some(&first));
            let mut node = Node::new("n1", NodeKind::ObtainItems { item: "iron_bar".to_string(), count: 5 }, Vec::new(), 5);
            node.status = NodeStatus::Abandoned;
            node.failures = 3;
            node.last_error = "Failed: no anvil in reach".to_string();
            smith.nodes = vec![node];
            smith.history.push(HistoryEntry { node: "n1".to_string(), started: 0, ended: 0, outcome: "abandoned".to_string() });
            super::close_goal(&mut smith, &live(&[]), true, deps);
        }
        let ambition = smith.ambition.as_ref().expect("ambition kept");
        assert_eq!((ambition.kind.as_str(), ambition.revisions.len()), ("smith", 0), "never redrawn");
        let stone = ambition.milestones.iter().find(|stone| stone.id == first).expect("the trace stays");
        assert!(lifescape_planner::set_aside(stone), "{stone:?}");
        let next = lifescape_planner::next_milestone(ambition, &[]).expect("a next milestone");
        assert_ne!(next.id, first);
        // Cooled AMBITION_CHANGE_TICKS: resumed only once the cooldown lapsed
        // and nothing else is drawable.
        let cooled = lifescape_planner::cooldown::cooled_keys(&smith.history, &|_| 0);
        assert!(cooled.contains(&lifescape_planner::milestone_cool_key("smith", &first)), "the set-aside cools: {cooled:?}");
    }

    /// A3 (user 2026-11-21): an `equip` milestone stuck on a piece nobody
    /// makes (the mages' amulet of power: not held, no ask, no fleet
    /// crafter) waits, cooled, with no block and no skill ban; the same
    /// stuck goal on a piece that has a way (the staff: a shop sells it)
    /// is the bot's failure and counts a block.
    #[test]
    fn an_equip_milestone_waits_on_gear_nobody_makes() {
        let deps = &crate::brain_deps::BrainDeps::live();
        for (piece, blocks, waits) in [("amulet_of_power", 0, true), ("magic_staff", 1, false)] {
            let mut mage = life_with(GoalKind::EquipBest { style: "magic".to_string() });
            mage.ambition = new_ambition("mage", "random", &BotNow { level_of: &|_| 1, coins: 0, held: &|_| 0 }, 3, &[], Stamp { tick: 0, secs: 0 }).ok();
            let ambition = mage.ambition.as_mut().expect("mage");
            let first = ambition.milestones.iter_mut().find(|stone| stone.status != MilestoneStatus::Done).expect("a milestone");
            first.target = lifescape_planner::Target::Equip { style: "magic".to_string() };
            let origin = first.id.clone();
            lifescape_planner::mark_drawn(&mut mage, Some(&origin));
            let mut buy = Node::new("n1", NodeKind::ObtainItems { item: piece.to_string(), count: 1 }, Vec::new(), 1);
            buy.status = NodeStatus::Abandoned;
            buy.failures = 3;
            buy.last_error = "Failed: no seller".to_string();
            let equip = Node::new("n2", NodeKind::EquipBest { style: "magic".to_string() }, vec!["n1".to_string()], 1);
            mage.nodes = vec![buy, equip];
            mage.history.push(HistoryEntry { node: "n1".to_string(), started: 0, ended: 0, outcome: "abandoned".to_string() });
            super::close_goal(&mut mage, &live(&[]), true, deps);
            let stone = mage.ambition.as_ref().and_then(|ambition| ambition.milestones.iter().find(|stone| stone.id == origin)).cloned().expect("milestone kept");
            assert_eq!(stone.blocked_count, blocks, "{piece}: {stone:?}");
            assert!(!lifescape_planner::set_aside(&stone), "{piece}");
            let cooled = lifescape_planner::cooldown::cooled_keys(&mage.history, &|_| 0);
            let key = lifescape_planner::milestone_cool_key("mage", &origin);
            assert_eq!(cooled.contains(&key), waits, "{piece}: cooled {cooled:?}");
            let banned = lifescape_planner::banned_skills(&mage.history, &|_| 0u64);
            assert!(banned.is_empty() || !waits, "{piece}: no skill ban while waiting, got {banned:?}");
            assert_eq!(mage.ambition.as_ref().map(|ambition| ambition.kind.as_str()), Some("mage"), "the ambition is kept");
        }
    }

    /// Lot 6 review (user decision 2026-11-19): a market shortfall cools
    /// its milestone `MILESTONE_SHORTFALL_COOL_TICKS`, so « market
    /// rejected: buyer holds X coins » never relaunches it every cycle:
    /// two shortfalls in a row never draw the same milestone inside the
    /// cooldown; once it lapses, it can be drawn again (never blocked).
    #[test]
    fn a_market_shortfall_cools_its_milestone() {
        fn shortfall(life: &mut Life) {
            let deps = &crate::brain_deps::BrainDeps::live();
            let mut buy = Node::new("n1", NodeKind::ObtainItems { item: "iron_bar".to_string(), count: 5 }, Vec::new(), 5);
            buy.status = NodeStatus::Abandoned;
            buy.failures = 3;
            buy.last_error = "market rejected: buyer holds 3 free coins, the raise needs 9".to_string();
            life.nodes = vec![buy];
            life.history.push(HistoryEntry { node: "n1".to_string(), started: 0, ended: 0, outcome: "abandoned".to_string() });
            super::close_goal(life, &live(&[]), true, deps);
        }
        let mut smith = life_with(GoalKind::Produce { item: "iron_dagger".to_string(), count: 10 });
        smith.ambition = new_ambition("smith", "random", &BotNow { level_of: &|_| 1, coins: 0, held: &|_| 0 }, 3, &[], Stamp { tick: 0, secs: 0 }).ok();
        let first = smith.ambition.as_ref().and_then(|ambition| lifescape_planner::next_milestone(ambition, &[])).map(|stone| stone.id.clone()).expect("a milestone");
        lifescape_planner::mark_drawn(&mut smith, Some(&first));
        shortfall(&mut smith);
        let fresh = |_: i64| 0u64;
        let draw = |life: &Life, ticks_since: &dyn Fn(i64) -> u64| lifescape_planner::draw_goal_origin_with(life, &|_| 1, ticks_since, &|_| false);
        let (_, origin) = draw(&smith, &fresh).expect("the next milestone");
        let second = origin.expect("a milestone origin");
        assert_ne!(second, first, "the cooled milestone is not relaunched at once");
        lifescape_planner::mark_drawn(&mut smith, Some(&second));
        shortfall(&mut smith);
        if let Ok((_, Some(third))) = draw(&smith, &fresh) {
            assert!(third != first && third != second, "both cooled, got {third}");
        }
        let lapsed = |_: i64| lifescape_planner::MILESTONE_SHORTFALL_COOL_TICKS;
        let (_, again) = draw(&smith, &lapsed).expect("a milestone after the cooldown");
        assert_eq!(again.as_deref(), Some(first.as_str()), "free again once the cooldown lapsed");
        let blocks: u32 = smith.ambition.as_ref().map(|ambition| ambition.milestones.iter().map(|stone| stone.blocked_count).sum()).unwrap_or(0);
        assert_eq!(blocks, 0, "never a block");
        let every_cooled = lifescape_planner::NoGoal::MilestonesBanned(Vec::new()).describe();
        assert!(every_cooled.contains("every open milestone cools"), "no banned skill to name: {every_cooled}");
    }
}

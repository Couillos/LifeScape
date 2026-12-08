//! Equipment a combat bot wants (user 2026-11-14: "les bots qui font de
//! la mêlée devraient vouloir le meilleur matériel pour leur combat
//! lvl"). Replaces the one-tier-at-a-time ladder for the CHOICE of
//! pieces (live 2026-11-14: level 40-58 fighters wearing a bronze med
//! helm and an iron dagger all bid on a BRONZE scimitar, one slot at a
//! time, never a platebody, boots or an amulet).
//!
//! Per slot (weapon, body, legs, helm, shield, boots, gloves, amulet,
//! cape), the bot wants the best F2P piece its levels let it wear,
//! better than what it owns, tradeable and obtainable without an
//! unfinished quest. "Best" is the combat model (user 2026-11-25): each
//! piece is rated by the kills it speeds up and the damage it spares
//! against the foes the bot fights or climbs toward (`gear_target`,
//! `melee_math::estimate`; the weapon follows the foe's weakness, in
//! melee, ranged or magic); the flat `gamedata::gear::score` only
//! serves when no foe is known.
//! It wants what it can AFFORD: every slot starts at its best piece; while
//! the expected prices add up to more than the gear budget, the dearest
//! slot steps down to its next cheaper piece (or drops out). Expected
//! price = the current market price once traded, else the high alchemy
//! value (nobody sells under it: the natural floor), at least 1.
//! Each want's ceiling is its share of the budget (expected × budget /
//! total) and nothing else: no income cap, no price band. Bids open at
//! the current price and climb with patience. The choice lives in
//! `gear_choice`, the step-down in `gear_budget`.
//!
//! Weapons: one-handers for melee and magic (a shield fills the off
//! hand), bows for ranged (two-handed: no shield). Ammunition and runes
//! are consumables sized by the tranches, never gear.
//!
//! Pure: levels, holdings, budget and prices come in as arguments; the
//! candidate list per style is built once (gamedata only).

use std::sync::OnceLock;

use lifescape_gamedata::equipment::{all_wearables, Wearable};
use lifescape_gamedata::gear::{score, Style, BODY, CAPE, FEET, HANDS, HEAD, LEGS, NECK, SHIELD, WEAPON};

pub use crate::gear_choice::plan_gear_from;
pub use crate::gear_keep::{kept_gear, spare_gear_units, unworn_upgrade};

/// Slots a bot equips, in purchase priority (weapon first).
pub const PLAN_SLOTS: [i64; 9] = [WEAPON, BODY, LEGS, HEAD, SHIELD, FEET, HANDS, NECK, CAPE];

/// One wearable a style may want.
#[derive(Debug, Clone)]
pub struct GearPiece {
    pub wearpos: i64,
    pub item: String,
    pub score: i64,
    pub(crate) entry: Wearable,
}

/// One piece the bot wants now, with its expected price and bid ceiling.
#[derive(Debug, Clone, PartialEq)]
pub struct GearWant {
    pub wearpos: i64,
    pub item: String,
    /// Combat gain over the best owned piece of the slot, in thousandths
    /// of the target worth (`gear_target::Frame::worth`; the flat style
    /// score gain when no target is known).
    pub gain: i64,
    pub expected: i64,
    pub ceiling: i64,
    /// Relative gain this piece brings over what the bot wears (0..1).
    /// Informational: it no longer caps the bid.
    pub uplift: f64,
}

pub(crate) fn is_tool(name: &str) -> bool {
    name.ends_with("_pickaxe") || (name.ends_with("_axe") && !name.contains("battleaxe"))
}

/// Some F2P way yields it without a quest (quest rewards stay out: the
/// market never carries them for a bot that has not done the quest).
fn quest_free(name: &str) -> bool {
    lifescape_gamedata::obtain::ways(name).iter().any(|way| way.quest.is_none() && way.quest_hints().is_empty())
}

/// Quest points of the finished quests (planner keys).
pub(crate) fn quest_points(quests_done: &[&str]) -> i64 {
    let done: Vec<String> = quests_done.iter().map(|quest| quest.to_string()).collect();
    lifescape_gamedata::quest_requirements::quest_points_of(&done)
}

/// True when some way of `name` is open to a bot holding `points` quest
/// points: a piece only the Champions' Guild sells (black full helm,
/// coif) is wanted once the bot passes its 32-point door (user
/// 2026-11-16, Q7), never bid on by a bot that can never buy it there.
pub(crate) fn reachable_with(name: &str, points: i64) -> bool {
    lifescape_gamedata::obtain::ways(name).iter().any(|way| way.kind != lifescape_gamedata::obtain::WayKind::Shop || way.quest_points <= points)
}

/// True when an NPC shop sells `item` to this bot now: every keeper
/// behind no door, the Champions' Guild keepers once the finished quests
/// give 32 quest points (user 2026-11-16, Q7), or the kit axe exception
/// (`obtain::kit_shop_route`). The gear pass walks such a piece to the
/// shop (an obtain step) instead of a bid nobody fills.
pub fn shop_route_open(item: &str, quests_done: &[&str]) -> bool {
    lifescape_gamedata::obtain::kit_shop_route(item) || lifescape_gamedata::obtain::merchant_route_for(item, quest_points(quests_done))
}

fn style_index(style: Style) -> usize {
    match style {
        Style::Melee => 0,
        Style::Ranged => 1,
        Style::Magic => 2,
    }
}

fn build(style: Style) -> Vec<GearPiece> {
    let mut out = Vec::new();
    for entry in all_wearables() {
        if !PLAN_SLOTS.contains(&entry.wearpos) || is_tool(&entry.name) {
            continue;
        }
        if style == Style::Ranged && entry.wearpos == SHIELD {
            continue;
        }
        // Melee and magic hold a shield: one-handed weapons only.
        if entry.wearpos == WEAPON && style != Style::Ranged && entry.wearpos2 == SHIELD {
            continue;
        }
        let value = score(&entry, style);
        if value <= 0 {
            continue;
        }
        let tradeable_f2p = lifescape_gamedata::objs_by_name(&entry.name).into_iter().next().is_some_and(|obj| obj.tradeable && obj.members == Some(false));
        if !tradeable_f2p || !lifescape_gamedata::obtain::obtainable_f2p(&entry.name) || !quest_free(&entry.name) {
            continue;
        }
        out.push(GearPiece { wearpos: entry.wearpos, item: entry.name.clone(), score: value, entry });
    }
    out.sort_by(|left, right| right.score.cmp(&left.score).then_with(|| left.item.cmp(&right.item)));
    out
}

/// Every piece `style` may want, best score first (built once).
pub fn candidates(style: Style) -> &'static [GearPiece] {
    static TABLES: OnceLock<[Vec<GearPiece>; 3]> = OnceLock::new();
    let tables = TABLES.get_or_init(|| [build(Style::Melee), build(Style::Ranged), build(Style::Magic)]);
    &tables[style_index(style)]
}

/// What the bot wants this pass (module doc). `owned`: pack, bank and
/// worn debug names; `budget`: coins the gear may take (a share of the
/// free wallet); `price_of`: expected price of one object.
pub fn plan_gear(style: Style, levels: &[(&str, i64)], quests_done: &[&str], owned: &[String], budget: i64, price_of: &dyn Fn(&str) -> i64) -> Vec<GearWant> {
    plan_gear_from(style, levels, quests_done, owned, budget, price_of, &|_| true)
}

/// True when `item` can be obtained now (live 2026-11-18: felix_rook,
/// defence 76, bid on a rune kiteshield nobody sells or smiths while
/// nathan_t's 529 mithril kiteshields went unsold): a resting ask on the
/// book, a shop route open to the bot, or a production way some fleet bot
/// has the level for (`fleet_level`: best fleet level of a skill). A
/// theoretical way (`obtainable_f2p`) is not enough.
pub fn obtainable_now(item: &str, has_ask: bool, shop_open: bool, fleet_level: &dyn Fn(&str) -> i64) -> bool {
    has_ask
        || shop_open
        || lifescape_gamedata::obtain::ways(item)
            .iter()
            .any(|way| way.is_production() && way.skill.as_ref().is_none_or(|(skill, level)| fleet_level(skill) >= *level))
}
/// True when `item` can be ORDERED: some production way needs a level at
/// most the fleet's best of its skill plus `DEMAND_REACH_LEVELS`, the
/// window a producer accepts a buy order for (user 2026-12-04: no bot ever
/// trained smithing past 90 because nobody bid on the rune platebody (99),
/// which nobody could make: only an order lifts a smith). A way with no
/// skill counts like in `obtainable_now`.
pub fn orderable(item: &str, fleet_level: &dyn Fn(&str) -> i64) -> bool {
    let reach = i64::from(crate::ambition::DEMAND_REACH_LEVELS);
    lifescape_gamedata::obtain::ways(item)
        .iter()
        .any(|way| way.is_production() && way.skill.as_ref().is_none_or(|(skill, level)| *level <= fleet_level(skill) + reach))
}
#[cfg(test)]
#[path = "gear_plan_tests.rs"]
mod tests;

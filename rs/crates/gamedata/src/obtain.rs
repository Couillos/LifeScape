//! Brain-facing obtain index: for any F2P object, every way to get it on
//! an F2P world, with what the way needs (skill level, inputs, tools,
//! coins, quest) and where it happens (F2P sites). Built on
//! `item_sources` (which says WHICH ways exist) plus the location and
//! rate tables (drops, spawns, stations, shop openers).
//!
//! Also owns the economy rules of PRD3 (decision D-A):
//! - `producible_f2p`: made or gathered by a player (recipe, skill
//!   harvest, mixing, spell, item-on-item script) from inputs that are
//!   themselves obtainable in F2P;
//! - `merchant_buy_allowed`: an NPC-shop purchase is legal only for an
//!   F2P object that is NOT producible in F2P.

#![forbid(unsafe_code)]

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use crate::item_sources::{sources_for_name, ItemSource};

/// Coarse family of a way, for display and for the planner's routing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WayKind {
    /// Recipe at a station or with tools (smith, cook, spin, craft…).
    Make,
    /// Skill harvest of a resource node (tree, rock, fishing spot).
    Gather,
    /// Non-skill harvest: shear, milk, pick, fill, tan, NPC service.
    Harvest,
    /// NPC death drop.
    Drop,
    /// Static ground spawn.
    Ground,
    /// NPC shop.
    Shop,
    /// NPC dialogue sale.
    Dialogue,
    /// Scripted grant: quest reward, item-on-item, loc search, gift.
    Script,
    /// Spell cast on an input.
    Spell,
    /// Mixed or dyed from inputs.
    Mix,
    /// Left after eating or drinking something.
    Leftover,
    /// Banknote of the base object (bank withdrawal).
    Note,
}

/// One concrete way to obtain an object.
#[derive(Debug, Clone)]
pub struct Way {
    pub kind: WayKind,
    /// What exactly: recipe row, NPC, shop, spell, loc…
    pub detail: String,
    /// Skill and level the way needs.
    pub skill: Option<(String, i64)>,
    /// Objects consumed per action.
    pub inputs: Vec<(String, i64)>,
    /// Objects carried but not consumed.
    pub tools: Vec<String>,
    /// Coins paid per action (shop price, dialogue cost, tanning fee).
    pub coins: i64,
    /// Drops per kill (drops only).
    pub rate: Option<f64>,
    /// Quantity range per action/drop when known.
    pub qty: Option<(i64, i64)>,
    /// NPC combat level (drops only).
    pub combat: Option<i64>,
    /// F2P quest the way needs (directory key, `quest_dragon`).
    pub quest: Option<String>,
    /// Quest points a door before the way's site asks (Champions' Guild
    /// keepers: 32, `champions_guild.rs2` `%qp < 32`); 0 = no such door.
    pub quest_points: i64,
    /// F2P sites `(x, z, level)` where it happens; empty = anywhere
    /// (item-on-item, spells) or unknown.
    pub sites: Vec<(i64, i64, i64)>,
    /// Server script file (scripted grants and dialogue sales).
    pub file: String,
    /// Odds that one action yields (`recipes::success_odds`: smelting
    /// iron 0.5, the ore lost on a miss); 1.0 for every certain way.
    pub success: f64,
}

impl Way {
    /// Quests the way's script file reads (coarse hint, see
    /// `script_sources::file_quests`); empty for data-driven ways.
    pub fn quest_hints(&self) -> Vec<String> {
        if self.file.is_empty() {
            return Vec::new();
        }
        crate::script_sources::file_quests(&self.file)
    }
}

impl Way {
    fn new(kind: WayKind, detail: impl Into<String>) -> Self {
        Way {
            kind,
            detail: detail.into(),
            skill: None,
            inputs: Vec::new(),
            tools: Vec::new(),
            coins: 0,
            rate: None,
            qty: None,
            combat: None,
            quest: None,
            quest_points: 0,
            sites: Vec::new(),
            file: String::new(),
            success: 1.0,
        }
    }

    /// Units one action yields on average: the quantity range's middle
    /// (1 when unknown) times the success odds. Inputs per unit made are
    /// `per action / expected_out` (2 iron ore per iron bar).
    pub fn expected_out(&self) -> f64 {
        let per_action = self.qty.map(|(low, high)| (low + high) as f64 / 2.0).filter(|qty| *qty > 0.0).unwrap_or(1.0);
        per_action * self.success
    }

    /// True for ways that produce the object from work (D-A families).
    pub fn is_production(&self) -> bool {
        match self.kind {
            WayKind::Make | WayKind::Gather | WayKind::Harvest | WayKind::Spell | WayKind::Mix => true,
            // A skill script or an item use with inputs is a recipe
            // (uncooked stew, chocolate cake); quest steps, NPC gifts and
            // cupboards are not production.
            // (Skill labels may take their inputs in the calling block:
            // `make_uncooked_stew` deletes nothing itself.)
            WayKind::Script => {
                self.quest.is_none()
                    && (self.file.starts_with("skill_")
                        || (!self.inputs.is_empty() && (self.detail.starts_with("[opheld") || self.detail.starts_with("[oplocu"))))
            }
            _ => false,
        }
    }

    /// One readable line: `drop goblin (combat 2) 2.34%/kill x1, 12 F2P sites`.
    pub fn describe(&self) -> String {
        let mut parts = vec![format!("{:?}", self.kind).to_lowercase(), self.detail.clone()];
        if let Some((skill, level)) = &self.skill {
            parts.push(format!("{skill} {level}"));
        }
        if let Some(combat) = self.combat {
            parts.push(format!("combat {combat}"));
        }
        if let Some(rate) = self.rate {
            parts.push(format!("{:.2}%/kill", rate * 100.0));
        }
        if let Some((low, high)) = self.qty {
            parts.push(if low == high { format!("x{low}") } else { format!("x{low}-{high}") });
        }
        if self.success < 1.0 {
            parts.push(format!("{:.0}% success", self.success * 100.0));
        }
        if !self.inputs.is_empty() {
            let inputs: Vec<String> = self.inputs.iter().map(|(name, count)| format!("{count} {name}")).collect();
            parts.push(format!("from {}", inputs.join(" + ")));
        }
        if !self.tools.is_empty() {
            parts.push(format!("with {}", self.tools.join(", ")));
        }
        if self.coins > 0 {
            parts.push(format!("{} gp", self.coins));
        }
        if let Some(quest) = &self.quest {
            parts.push(format!("quest {quest}"));
        }
        if self.quest_points > 0 {
            parts.push(format!("{} quest points", self.quest_points));
        }
        match self.sites.len() {
            0 => {}
            1 => parts.push(format!("at {:?}", self.sites[0])),
            count => parts.push(format!("{count} sites, e.g. {:?}", self.sites[0])),
        }
        parts.join(" | ")
    }
}

fn npc_sites(npc_id: usize) -> Vec<(i64, i64, i64)> {
    crate::f2p::f2p_npc_spawns(Some(npc_id)).iter().map(|spawn| (spawn.x, spawn.z, spawn.level)).collect()
}

/// Quest points a shop keeper's spawn asks, `None` when no bot reaches
/// it: a gate no bot passes (a routed shop floor underground passes) or
/// a quest's own door (`access::Gate::Quest`, never opened). The
/// Champions' Guild door (`access::Gate::QuestPoints`, 32) is a way with
/// its quest points (user 2026-11-16, Q7: rare-shop purchases are open to
/// every bot that holds the points; the planner climbs the quest-point
/// ladder otherwise).
fn shop_site_need((x, z, level): (i64, i64, i64)) -> Option<i64> {
    // The Dwarven Mine keepers (Nurmof) are routed shop floors.
    let routed = crate::access::shop_floor_routed(x, z, level);
    let mut points = 0;
    for gate in crate::access::gates_at(x, z, level) {
        match gate {
            crate::access::Gate::QuestPoints { points: needed, .. } => points = points.max(needed),
            crate::access::Gate::Quest { .. } => return None,
            crate::access::Gate::Underground if routed => {}
            other if crate::access::impassable(&other) => return None,
            _ => {}
        }
    }
    Some(points)
}

fn npc_sites_by_name(name: &str) -> Vec<(i64, i64, i64)> {
    crate::npcs_by_name(name).iter().flat_map(|npc| npc_sites(npc.npc_id)).collect()
}

/// True for a station any F2P bot may work: never Tutorial Island (its
/// mine furnace and anvils, `tutorial/util.rs2` `in_tutorial_island`:
/// x 3053..=3156 z 3056..=3136, mine x 3072..=3118 z 9492..=9535, out of
/// reach once the tutorial ends), never Doric's anvils (`smithing.rs2`:
/// "You must complete Doric's Quest", no quest gate rides a site).
pub fn station_open(loc: &str, x: i64, z: i64) -> bool {
    let tutorial = ((3053..=3156).contains(&x) && (3056..=3136).contains(&z)) || ((3072..=3118).contains(&x) && (9492..=9535).contains(&z));
    !tutorial && loc != "doric_anvil"
}

fn station_sites(kind: &str) -> Vec<(i64, i64, i64)> {
    crate::stations::stations_of(kind)
        .iter()
        .filter(|station| crate::free_zones::is_free(station.x, station.z) && station_open(&station.loc, station.x, station.z))
        .map(|station| (station.x, station.z, station.level))
        .collect()
}

fn price_of(name: &str) -> i64 {
    crate::objs_by_name(name).into_iter().next().map(|obj| obj.price.max(1)).unwrap_or(1)
}

/// Station kind, tools and skill of a dumped recipe kind.
fn recipe_frame(kind: &str) -> (Option<&'static str>, &'static [&'static str], &'static str) {
    match kind {
        "smith" => (Some("anvil"), &["hammer"], "smithing"),
        "smelt" => (Some("furnace"), &[], "smithing"),
        "cook" => (Some("range"), &[], "cooking"),
        "leather" => (None, &["needle", "thread"], "crafting"),
        "gem" => (None, &["chisel"], "crafting"),
        "spin" => (Some("spinningwheel"), &[], "crafting"),
        "pottery_shape" => (Some("potterywheel"), &[], "crafting"),
        "pottery_fire" => (Some("potteryoven"), &[], "crafting"),
        "jewellery" => (Some("furnace"), &[], "crafting"),
        "string" => (None, &[], "crafting"),
        "cook_prep" => (None, &[], "cooking"),
        "runecraft" => (Some("ruin"), &[], "runecraft"),
        "firemaking" => (None, &["tinderbox"], "firemaking"),
        "mill" => (Some("hopper"), &[], "cooking"),
        _ => (None, &[], "crafting"),
    }
}

/// Recipe inputs that are carried, never consumed: jewellery moulds and
/// runecraft talismans (server `jewellery.rs2`, `runecraft.rs2`).
fn carried_tool(name: &str) -> bool {
    name.ends_with("_mould") || name.ends_with("_talisman")
}

fn make_way(kind: &str, row: &str, level: i64, inputs: Vec<(String, i64)>, station: Option<String>) -> Way {
    let (default_station, tools, skill) = recipe_frame(kind);
    let mut way = Way::new(WayKind::Make, format!("{kind} {row}"));
    way.skill = Some((skill.to_string(), level.max(1)));
    // Tools ride the input list in `extra_recipes` (tinderbox, the
    // jewellery mould, the altar's talisman): keep consumed inputs and
    // carried tools apart. A mould casts again and again; a talisman opens
    // the ruins and stays in the pack (`runecraft.rs2` never deletes it).
    let (kept, consumed): (Vec<(String, i64)>, Vec<(String, i64)>) =
        inputs.into_iter().partition(|(name, _)| tools.contains(&name.as_str()) || carried_tool(name));
    way.inputs = consumed;
    way.tools = tools.iter().map(|tool| tool.to_string()).collect();
    for (name, _) in kept {
        if !way.tools.contains(&name) {
            way.tools.push(name);
        }
    }
    way.success = crate::recipes::success_odds(row);
    if let Some(station) = station.as_deref().or(default_station) {
        way.sites = station_sites(station);
    }
    way
}

/// Every way to obtain `item` (debug name) on an F2P world.
pub fn ways(item: &str) -> Vec<Way> {
    if let Some(cached) = index().ways.get(item) {
        return cached.clone();
    }
    compute_ways(item)
}

fn compute_ways(item: &str) -> Vec<Way> {
    sources_for_name(item).into_iter().filter_map(|source| way_of(item, source)).collect()
}

/// Ways of every F2P object plus the obtainable closure, computed once.
struct Index {
    ways: HashMap<String, Vec<Way>>,
    obtainable: HashSet<String>,
}

/// True when some F2P way carries `name` as a tool (a chisel, a hammer,
/// a mould, an axe, a net…): never consumed by the work. After a market
/// delivery the pack is banked but its tools (user 2026-11-19: the paused
/// task resumes from the square with them).
pub fn is_carried_tool(name: &str) -> bool {
    static TOOLS: OnceLock<HashSet<String>> = OnceLock::new();
    TOOLS.get_or_init(|| index().ways.values().flatten().flat_map(|way| way.tools.iter().cloned()).collect()).contains(name)
}

fn index() -> &'static Index {
    static INDEX: OnceLock<Index> = OnceLock::new();
    INDEX.get_or_init(|| {
        let mut ways = HashMap::new();
        for obj in crate::f2p::f2p_objs() {
            if let Some(name) = obj.name {
                ways.insert(name.to_string(), compute_ways(name));
            }
        }
        // Fixed point: an object is obtainable once one of its ways
        // needs nothing, or only inputs already known obtainable.
        let mut obtainable: HashSet<String> = HashSet::new();
        loop {
            let mut grew = false;
            for (name, list) in &ways {
                if obtainable.contains(name) {
                    continue;
                }
                let reachable = list.iter().any(|way| match way.kind {
                    WayKind::Drop => way.rate.is_some_and(|rate| rate > 0.0),
                    _ => way.inputs.iter().all(|(input, _)| obtainable.contains(input)),
                });
                if reachable {
                    obtainable.insert(name.clone());
                    grew = true;
                }
            }
            if !grew {
                break;
            }
        }
        Index { ways, obtainable }
    })
}

/// How a non-member reaches one F2P shop's keepers (user 2026-11-16, Q7:
/// a shop behind a condition is open to every bot that fulfils it): the
/// F2P quest its opener asks (`f2p::f2p_shop_access`: Oziach after
/// Dragon Slayer), the fewest quest points a keeper's spawn asks at its
/// door (Champions' Guild: 32), and the keeper sites a bot reaches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShopReach {
    /// Quest directory (`quest_dragon`), `None` for an ungated opener.
    pub quest: Option<String>,
    pub quest_points: i64,
    pub sites: Vec<(i64, i64, i64)>,
}

/// `ShopReach` of `shop`; `None` when no keeper is reachable: no F2P
/// opener (Magic Guild, members; Lundail in the Mage Arena, off the F2P
/// map), or every keeper behind a door no bot opens.
pub fn shop_reach(shop: &str) -> Option<ShopReach> {
    // Pure function of the dumps: once per shop per process.
    static MEMO: OnceLock<std::sync::Mutex<HashMap<String, Option<ShopReach>>>> = OnceLock::new();
    let table = MEMO.get_or_init(Default::default);
    if let Some(known) = table.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).get(shop) {
        return known.clone();
    }
    let found = compute_shop_reach(shop);
    table.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).insert(shop.to_string(), found.clone());
    found
}

fn compute_shop_reach(shop: &str) -> Option<ShopReach> {
    let access = crate::f2p::f2p_shop_access(shop)?;
    // A keeper behind a door no bot opens is no way at all; the
    // Champions' Guild keepers carry the door's quest points (Scavvo's
    // rune pieces, Valaine's adamant platebody).
    let reached: Vec<((i64, i64, i64), i64)> = access.npcs.iter().flat_map(|npc| npc_sites(*npc)).filter_map(|site| shop_site_need(site).map(|points| (site, points))).collect();
    let quest_points = reached.iter().map(|(_, points)| *points).min()?;
    Some(ShopReach { quest: access.quest, quest_points, sites: reached.into_iter().map(|(site, _)| site).collect() })
}

fn way_of(item: &str, source: ItemSource) -> Option<Way> {
    let way = match source {
        ItemSource::Shop { shop } => {
            let reach = shop_reach(&shop)?;
            let mut way = Way::new(WayKind::Shop, shop);
            way.coins = price_of(item);
            way.quest = reach.quest;
            way.quest_points = reach.quest_points;
            way.sites = reach.sites;
            way
        }
        ItemSource::Spawn { x, z, level } => {
            let mut way = Way::new(WayKind::Ground, "ground spawn");
            way.sites = vec![(x, z, level)];
            way
        }
        ItemSource::Recipe { kind, row, level } => {
            let recipe = crate::recipes::all_recipes(Some(&kind)).into_iter().find(|entry| entry.source == row)?;
            make_way(&kind, &row, level, recipe.inputs.clone(), None)
        }
        ItemSource::Extra { kind, row, level } => {
            let recipe = crate::extra_recipes::by_kind(&kind).into_iter().find(|entry| entry.source == row)?;
            make_way(&kind, &row, level, recipe.inputs.clone(), recipe.station.clone())
        }
        ItemSource::Burnt { row } => {
            let mut way = Way::new(WayKind::Make, format!("burnt while cooking {row}"));
            way.sites = station_sites("range");
            way
        }
        ItemSource::Drop { npc, npc_id, rate, qty_min, qty_max } => {
            let mut way = Way::new(WayKind::Drop, npc);
            way.rate = Some(rate);
            way.qty = (qty_min >= 0).then_some((qty_min, qty_max.max(qty_min)));
            way.combat = crate::npc_by_id(npc_id).map(|row| row.vislevel);
            way.sites = npc_sites(npc_id);
            way
        }
        ItemSource::BankNote { base_id } => {
            let base = crate::obj_by_id(base_id).and_then(|obj| obj.name).unwrap_or("?");
            let mut way = Way::new(WayKind::Note, format!("note of {base}"));
            way.inputs = vec![(base.to_string(), 1)];
            way
        }
        ItemSource::Woodcut { level } => gather_way("woodcutting", "woodcut", item, level, vec!["bronze_axe".to_string()]),
        ItemSource::Mine { level } => {
            let mut way = gather_way("mining", "mining", item, level, vec!["bronze_pickaxe".to_string()]);
            way.quest = gather_quest(item).map(str::to_string);
            way
        }
        ItemSource::Fish { level, tool } => {
            // The tier's bait (feathers for trout and salmon, fishing bait
            // for sardines, herring and pike) is consumed one per catch
            // (`fishing.rs2` `inv_del(inv, $bait, 1)`): a real input, sized
            // with the quota like any other.
            let mut way = gather_way("fishing", "fishing", item, catch_level(item, level), vec![tool]);
            way.inputs = fish_bait(item, level).map(|bait| vec![(bait.to_string(), 1)]).unwrap_or_default();
            way
        }
        ItemSource::Shear => {
            let mut way = Way::new(WayKind::Harvest, "shear sheep");
            way.tools = vec!["shears".to_string()];
            way.sites = npc_sites_by_name("sheepunsheered");
            way
        }
        ItemSource::Milk => {
            let mut way = Way::new(WayKind::Harvest, "milk a dairy cow");
            way.inputs = vec![("bucket_empty".to_string(), 1)];
            way
        }
        ItemSource::Pick { field } => {
            let mut way = Way::new(WayKind::Harvest, format!("pick {field}"));
            way.sites = station_sites(&field);
            way
        }
        ItemSource::Fill { point } => {
            let container = match item {
                "bucket_water" => "bucket_empty",
                "jug_water" => "jug_empty",
                "bowl_water" | "bowl_of_water" => "bowl_empty",
                "vial_water" => "vial_empty",
                _ => "",
            };
            let mut way = Way::new(WayKind::Harvest, format!("fill at a {point}"));
            if !container.is_empty() {
                way.inputs = vec![(container.to_string(), 1)];
            }
            way.sites = ["fountain", "sink", "well"].iter().flat_map(|kind| station_sites(kind)).collect();
            way
        }
        ItemSource::Tan { cost_gp } => {
            let mut way = Way::new(WayKind::Harvest, "tanner (Al-Kharid)");
            way.coins = cost_gp;
            way.inputs = vec![("cow_hide".to_string(), 1)];
            way.sites = npc_sites_by_name("tanner");
            way
        }
        ItemSource::Service { service } => {
            let npc = if service.starts_with("aggie") { "aggie" } else { "wyson_the_gardener" };
            // Aggie's dyes (`aggie.rs2`): 2 onions, 3 redberries or 2 woad
            // leaves and 5 coins per dye.
            let dye_input = match (service.as_str(), item) {
                ("aggie_dye", "yellowdye" | "yellow_dye") => Some(("onion", 2)),
                ("aggie_dye", "reddye" | "red_dye") => Some(("redberries", 3)),
                ("aggie_dye", "bluedye" | "blue_dye") => Some(("woadleaf", 2)),
                _ => None,
            };
            let mut way = Way::new(WayKind::Harvest, service);
            if let Some((input, count)) = dye_input {
                way.inputs = vec![(input.to_string(), count)];
                way.coins = 5;
            }
            way.sites = npc_sites_by_name(npc);
            way
        }
        ItemSource::DialogueBuy { npc, npc_id, cost, qty, file } => {
            let mut way = Way::new(WayKind::Dialogue, npc);
            way.file = file;
            way.coins = cost;
            way.qty = Some((qty, qty));
            way.sites = npc_sites(npc_id);
            way
        }
        ItemSource::Grant { trigger, subject, consumes, coins, quest, file } => {
            // A recipe handing back the container of one of its inputs
            // (the cake returns the milk's bucket) is a leftover, not a
            // way to make that container.
            let stem = item.split('_').next().unwrap_or(item);
            let returned = item.ends_with("_empty") && consumes.iter().any(|(input, _)| input != item && input.split('_').next() == Some(stem));
            let kind = if returned { WayKind::Leftover } else { WayKind::Script };
            let mut way = Way::new(kind, format!("[{trigger},{subject}]"));
            way.file = file;
            way.inputs = consumes;
            way.coins = coins;
            way.quest = quest;
            if trigger.starts_with("opnpc") {
                way.sites = npc_sites_by_name(&subject);
            } else if trigger.starts_with("oploc") {
                way.sites = crate::locs_by_name(&subject)
                    .iter()
                    .flat_map(|loc| loc.spawns.iter().filter(|spot| crate::free_zones::is_free(spot.x, spot.z)).map(|spot| (spot.x, spot.z, spot.level)))
                    .collect();
            }
            way
        }
        ItemSource::Spell { spell, input } => {
            let level = crate::spells::all_spells().into_iter().find(|row| row.spell == spell).map(|row| row.level).unwrap_or(1);
            // The cast burns its runes (`spells` table) with the object.
            let runes: Vec<(String, i64)> = crate::spells::all_spells()
                .into_iter()
                .find(|row| row.spell == spell)
                .map(|row| row.runes.iter().map(|(rune, count)| (rune.to_string(), *count)).collect())
                .unwrap_or_default();
            let mut way = Way::new(WayKind::Spell, spell);
            way.skill = Some(("magic".to_string(), level));
            way.inputs = vec![(input, 1)];
            way.inputs.extend(runes);
            way
        }
        ItemSource::Mix { kind, inputs } => {
            let mut way = Way::new(WayKind::Mix, kind);
            // Crafting 1 on every Mix way: the server asks no level, but the
            // producers' scorer (`bid_response::make_cost`) only weighs
            // skilled recipe ways, and a dyed cape pays 2.5 Crafting XP
            // (`dye_cape.rs2` `stat_advance(crafting, 25)`; mixing two dyes
            // pays none, `method_way::action_xp`).
            way.skill = Some(("crafting".to_string(), 1));
            way.inputs = inputs.into_iter().map(|input| (input, 1)).collect();
            way
        }
        ItemSource::Leftover { from } => {
            let mut way = Way::new(WayKind::Leftover, format!("after consuming {from}"));
            way.inputs = vec![(from, 1)];
            way
        }
    };
    Some(way)
}

/// Level `item` is caught at in the tier opening at `level`: the second
/// catch of a tier opens later (`fishing.rs2` second level: herring 10
/// on the sardine bait tier, salmon 30 on the trout fly tier, tuna 35 on
/// the harpoon tier). Live admin 2026-11-15: herring planned at fishing
/// 5, the server refused it under 10.
fn catch_level(item: &str, level: i64) -> i64 {
    crate::fishing::all_fish_tiers()
        .into_iter()
        .find(|tier| tier.level == level && tier.products.contains(&item))
        .map(|tier| if tier.products.iter().position(|name| *name == item).unwrap_or(0) > 0 && tier.second_level > level { tier.second_level } else { level })
        .unwrap_or(level)
}

/// Bait one catch of `item` burns at the tier opening at `level`.
fn fish_bait(item: &str, level: i64) -> Option<&'static str> {
    crate::fishing::all_fish_tiers()
        .into_iter()
        .find(|tier| tier.level == level && tier.products.contains(&item))
        .and_then(|tier| tier.bait)
}

/// F2P quest a gather way needs (server content, rev 274): rune
/// essence is mined only past Aubury's teleport, which
/// `skill_runecraft/scripts/essence_mine.rs2` refuses while
/// `%runemysteries < ^runemysteries_complete` (Rune Mysteries).
pub fn gather_quest(item: &str) -> Option<&'static str> {
    match item {
        "blankrune" => Some("quest_runemysteries"),
        _ => None,
    }
}

fn gather_way(skill: &str, site_kind: &str, item: &str, level: i64, tools: Vec<String>) -> Way {
    let mut way = Way::new(WayKind::Gather, format!("{skill} {item}"));
    way.skill = Some((skill.to_string(), level.max(1)));
    way.tools = tools;
    way.sites = crate::danger::sites(site_kind, item);
    way
}

/// True when some F2P way yields `item`, every input of that way being
/// itself obtainable (fixed point over the F2P objects: cycle-safe).
pub fn obtainable_f2p(item: &str) -> bool {
    index().obtainable.contains(item)
}

/// D-A: a player can make or gather `item` in F2P — some production way
/// (recipe, skill harvest, mixing, spell, item-on-item script) whose
/// every input is itself obtainable in F2P.
pub fn producible_f2p(item: &str) -> bool {
    ways(item).iter().any(|way| {
        way.is_production() && way.inputs.iter().all(|(input, _)| input != item && obtainable_f2p(input))
    })
}

/// True when an NPC shop route open to EVERY bot exists for `item`: the
/// merchant rule allows the purchase AND some shop behind no quest-point
/// door stocks it (live 2026-11-14: black_full_helm passed D-A with no
/// shop anywhere, `shopbuy` failed "no reachable shop" on every pass).
/// A Champions' Guild piece answers `merchant_route_for` with the bot's
/// quest points.
pub fn merchant_route(item: &str) -> bool {
    merchant_route_for(item, 0)
}

/// `merchant_route` for a bot holding `quest_points` (Champions' Guild:
/// 32, user 2026-11-16 Q7). `i64::MAX`: any shop route at all.
pub fn merchant_route_for(item: &str, quest_points: i64) -> bool {
    merchant_buy_allowed(item) && ways(item).iter().any(|way| way.kind == WayKind::Shop && way.quest_points <= quest_points)
}

/// Fewest quest points a shop selling `item` asks at its door, `None`
/// when no shop sells it (0: an open keeper exists).
pub fn shop_quest_points(item: &str) -> Option<i64> {
    ways(item).iter().filter(|way| way.kind == WayKind::Shop).map(|way| way.quest_points).min()
}

/// Cheapest F2P NPC-shop price of `item` at base stock, the server
/// formula (`shop.rs2` `calc_shop_value`: cost × max(100, sell
/// multiplier) / 1000, at least 1), at a keeper a non-member reaches:
/// the cheapest first unit of `shop_buy::purchase_steps`, the same shops
/// as the shop ways (`shop_reach`, quest-gated keepers included). `None`
/// when no such keeper stocks it: never a guessed price, never a shop
/// off the F2P map or closed on an F2P world (plan équilibre step 7,
/// 2026-11-19: Lundail's 20-coin nature runes, the Fancy dress shop's
/// yellow cape). Understocked shops charge more; the buy itself still
/// checks the coins the trade asks.
pub fn merchant_price(item: &str) -> Option<i64> {
    // Pure function of the dumps: once per object per process.
    static MEMO: OnceLock<std::sync::Mutex<HashMap<String, Option<i64>>>> = OnceLock::new();
    let table = MEMO.get_or_init(Default::default);
    if let Some(known) = table.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).get(item) {
        return *known;
    }
    let found = crate::shop_buy::purchase_steps(item, 0).iter().map(|step| step.price).min();
    table.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).insert(item.to_string(), found);
    found
}

/// True for an F2P woodcutting axe (never a battleaxe): the axe of the
/// permanent tool kit.
pub fn kit_axe(item: &str) -> bool {
    item.ends_with("_axe")
        && !item.contains("battleaxe")
        && crate::objs_by_name(item).into_iter().next().is_some_and(|obj| obj.members == Some(false))
}

/// D-A exception (user 2026-11-14, permanent tool kit): every bot owns an
/// axe, and "a market bid at 1-2 coins nobody fills is not acceptable:
/// if nobody sells, the shop". A kit axe some F2P shop stocks (Bob's
/// Brilliant Axes: bronze, iron, steel) may be bought there, by the
/// brain's kit step only (`shop:buy` beside its `market:buy`: a covered
/// ask first). Graph obtains keep D-A (`merchant_buy_allowed`): their
/// axes wait for a smith. Every merchant route counts too.
pub fn kit_shop_route(item: &str) -> bool {
    merchant_route(item) || (kit_axe(item) && ways(item).iter().any(|way| way.kind == WayKind::Shop))
}

/// A shop purchase the kit executor accepts: D-A (`merchant_buy_allowed`)
/// or the kit axe exception (`kit_shop_route`).
pub fn shop_buy_allowed(item: &str) -> bool {
    merchant_buy_allowed(item) || kit_shop_route(item)
}

/// Merchant purchases (user rule 2026-11-15, replacing D-A of
/// 2026-11-13: "autorise tous les achats aux marchands de tous les
/// items, mais pas la vente"): any F2P object may be bought from a
/// keeper that stocks it, producible or dropped alike, like a 2004
/// player buying moulds in Al Kharid; selling to an NPC stays off. The
/// shop's price then caps what a buyer pays on the market.
pub fn merchant_buy_allowed(item: &str) -> bool {
    crate::objs_by_name(item).into_iter().next().is_some_and(|obj| obj.members == Some(false))
}

/// True when an NPC shop (or an NPC's dialogue sale) is the ONLY F2P
/// way to get `item`: nothing makes, gathers, drops or spawns it. The
/// guides price an object at a shop only then (user 2026-11-28: « je
/// veux les prix du marché pour tout, sauf les items qui se trouvent
/// uniquement en magasin en f2p »).
pub fn shop_only_f2p(item: &str) -> bool {
    let found = ways(item);
    found.iter().any(|way| matches!(way.kind, WayKind::Shop | WayKind::Dialogue))
        && found.iter().all(|way| matches!(way.kind, WayKind::Shop | WayKind::Dialogue | WayKind::Note))
}

/// Why an F2P tradeable object has no F2P way at all (rev 274 truth):
/// `None` when some way exists.
pub fn unobtainable_reason(item: &str) -> Option<&'static str> {
    if !ways(item).is_empty() {
        return None;
    }
    let reason = if ["_trim", "_gold", "_guthix", "_saradomin", "_zamorak"].iter().any(|suffix| item.ends_with(suffix)) {
        "treasure trail reward (clue scrolls are members in rev 274)"
    } else if ["partyhat", "santa_hat", "halloweenmask", "easter_egg", "christmas_cracker", "pumpkin"].iter().any(|mark| item.contains(mark)) {
        "holiday event item"
    } else if item.starts_with("macro_") {
        "random event item"
    } else if item.starts_with("newbie") {
        "Tutorial Island item"
    } else if ["tbwt_", "mm_", "chompy", "viking_", "wolfengloves_", "discofreturning", "farmers_fork", "highwayman_mask"]
        .iter()
        .any(|mark| item.contains(mark))
    {
        "members quest or minigame item"
    } else {
        "no F2P source in rev 274 (members-only shop, drop or recipe)"
    };
    Some(reason)
}

#[cfg(test)]
#[path = "obtain_tests.rs"]
mod tests;

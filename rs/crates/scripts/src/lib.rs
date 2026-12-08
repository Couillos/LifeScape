//! Supervised bot scripts: one trait, one compiled registry.
//!
//! Every script the orchestrator can launch. Every entry runs for
//! real through the SDK; unknown names report errors, never silent stubs.

pub mod activities;
pub mod contract;
pub mod devtools;
pub mod devtools_check;
pub mod devtools_dispose;
pub mod devtools_probe;
pub mod kit;
pub mod legacy;
pub mod market_client;
pub mod market_ops;
pub mod market_handover;
pub mod market_lots;
pub mod maze;
pub mod maze_doors;
pub mod quests;
pub mod randomevent;
pub mod randomevent_full;
pub mod rescues;
pub mod skill_walk;
pub mod tables_live;
pub mod tutorial;
pub(crate) mod tutorial_detect;
pub mod tutorial_design;
pub(crate) mod tutorial_skills;

use lifescape_sdk::{Bot, Error};

pub use tables_live::{LIVETABLES, attach_live_tables};

/// A supervised script: the session owns the connection, the script only
/// names the destination. Args come from the orchestrator (`run t01 goto
/// 3200 3227`), never from the script itself.
pub trait Script {
    fn name(&self) -> &'static str;
    fn run(&self, bot: &mut Bot, args: &[String]) -> ScriptResult;
}

/// Script exit: Ok(code) on success, Err for failures.
pub type ScriptResult = Result<i32, ScriptError>;

#[derive(Debug)]
pub enum ScriptError {
    Sdk(Error),
    /// Contract error: bad arguments or a dispatch the script can never
    /// serve (unknown item, level below the recipe, missing table). The
    /// same launch fails the same way, so the brain never retries it.
    Usage(String),
    /// Runtime failure in the world (nothing caught, trade refused, bank
    /// unreachable, died en route): a retry may succeed, so the brain
    /// counts it against the node's failure budget.
    Failed(String),
    /// A typed requirement the run cannot meet on its own (tool, input,
    /// food, access): carries what is missing so the brain can file it
    /// as a sub-task. Raised by the kit, mapped to `stop: blocked`.
    Blocked { missing: Vec<String> },
}

impl std::fmt::Display for ScriptError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ScriptError::Sdk(err) => write!(formatter, "{err}"),
            ScriptError::Usage(text) => write!(formatter, "usage: {text}"),
            ScriptError::Failed(text) => write!(formatter, "failed: {text}"),
            ScriptError::Blocked { missing } => write!(formatter, "blocked, missing: {}", missing.join(", ")),
        }
    }
}

impl std::error::Error for ScriptError {}

/// Kind of a silent loop the kit's progress guard failed (`no progress: …`):
/// the errors page files it with the daemon's own idle detector rows.
pub const NO_PROGRESS_KIND: &str = "no_progress";

impl ScriptError {
    /// Coarse type: `Sdk`, `Usage`, `Failed`, `Blocked`.
    pub fn type_name(&self) -> &'static str {
        match self {
            ScriptError::Sdk(_) => "Sdk",
            ScriptError::Usage(_) => "Usage",
            ScriptError::Failed(_) => "Failed",
            ScriptError::Blocked { .. } => "Blocked",
        }
    }

    /// Fine kind the errors page groups by: the SDK kind for an SDK error,
    /// `no_progress` for the kit's progress guard, else the type name.
    pub fn kind(&self) -> &'static str {
        match self {
            ScriptError::Sdk(err) => err.kind(),
            ScriptError::Failed(text) if text.starts_with("no progress") => NO_PROGRESS_KIND,
            other => other.type_name(),
        }
    }

    /// The text without the type prefix (`Display` is `<prefix>: <detail>`
    /// once; an SDK error keeps its own prefix there).
    pub fn detail(&self) -> String {
        match self {
            ScriptError::Sdk(err) => err.detail(),
            ScriptError::Usage(text) | ScriptError::Failed(text) => text.clone(),
            ScriptError::Blocked { missing } => missing.join(", "),
        }
    }

    /// Replay dossier path of a travel failure, when one was written.
    pub fn dossier(&self) -> Option<String> {
        match self {
            ScriptError::Sdk(err) => err.dossier_path().map(|path| path.display().to_string()),
            _ => None,
        }
    }

    /// Operator stop or dead transport: the run is over, no retry loop
    /// may swallow it (a stopped run freezes the tick, so a deadline in
    /// ticks never ends the loop).
    pub fn ends_run(&self) -> bool {
        matches!(self, ScriptError::Sdk(Error::Interrupted(_) | Error::Io(_) | Error::Login(_)))
    }
}

impl From<Error> for ScriptError {
    fn from(err: Error) -> ScriptError {
        match err {
            Error::Blocked { missing } => ScriptError::Blocked { missing },
            other => ScriptError::Sdk(other),
        }
    }
}

/// True for a missing requirement: the session maps it to `stop: blocked`
/// instead of failing the run.
/// Runtime failure stamped with where the bot stands, once and in the
/// common spelling (lot 2b): `"<what> at (x,z,level)"`. Every
/// `ScriptError::Failed` a script raises goes through it (or `fail_cause`)
/// instead of formatting the position itself.
pub fn fail(bot: &Bot, what: impl std::fmt::Display) -> ScriptError {
    ScriptError::Failed(format!("{what} at {}", lifescape_sdk::logline::pos_lxz(bot.position())))
}

/// `fail` with the error that caused it, printed once after the position:
/// `"<what> at (x,z,level): <cause>"`. The cause keeps its own kind word
/// (`timeout: …`), never doubled by the caller.
pub fn fail_cause(bot: &Bot, what: impl std::fmt::Display, cause: &dyn std::fmt::Display) -> ScriptError {
    ScriptError::Failed(format!("{what} at {}: {cause}", lifescape_sdk::logline::pos_lxz(bot.position())))
}

pub fn is_blocked(error: &ScriptError) -> bool {
    matches!(error, ScriptError::Blocked { .. })
}

/// Test data roots: the directory holding the `lostcity` checkout (first
/// ancestor that has the map pack: works from the main checkout and from
/// `.claude/worktrees/*`) and this checkout's own `gamedata/data`.
#[cfg(test)]
pub(crate) fn test_roots() -> (std::path::PathBuf, std::path::PathBuf) {
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = manifest
        .ancestors()
        .find(|dir| dir.join("lostcity/engine/data/pack/.cache/maps-server.zip").is_file())
        .map(std::path::Path::to_path_buf)
        .unwrap_or_else(|| manifest.join("../../../.."));
    (root, manifest.join("../../../gamedata/data"))
}

/// Real planner context for offline tests: static world plus tables from
/// the repo dumps (same layout as the nav golden tests). The keepalive is
/// primed as just-sent so plans run pure and fail at the dead socket,
/// like live walks with no connection would.
#[cfg(test)]
pub(crate) fn wire_nav(bot: &mut Bot) {
    let (root, data) = test_roots();
    let zip = root.join("lostcity/engine/data/pack/.cache/maps-server.zip");
    let gametypes = std::fs::read_to_string(data.join("gametypes.json")).expect("gametypes");
    let overrides = std::fs::read_to_string(data.join("nav_overrides.json")).expect("overrides");
    let defs = lifescape_nav::loctypes::parse_loctypes(&gametypes, &overrides).expect("loctypes");
    let world = lifescape_nav::static_world::StaticWorld::open(&zip, defs).expect("static world");
    let zones = lifescape_nav::f2p::load_zones(&root.join("lostcity/content/maps/free2play.csv")).expect("f2p");
    world.set_f2p(zones);
    let tables = lifescape_nav::tables::Tables::load(&data).expect("tables");
    world.set_sky_floors(tables.sky_floors.clone());
    world.set_npc_blockers(tables.npc_blockers.clone());
    bot.nav_world = Some(world);
    bot.nav_tables = Some(std::sync::Arc::new(tables));
    bot.last_keepalive = Some(std::time::Instant::now());
    bot.last_send_tick = bot.world.ticks;
}

/// Mapless worker against a real nav service (repo dumps): no painted
/// world, only the plan handle — the same shape as a live worker. Keep
/// the service handle alive for the whole test.
#[cfg(test)]
pub(crate) fn served_nav_bot(socket_tag: &str) -> (Bot, std::sync::Arc<lifescape_nav::service::Service>) {
    let mut bot = Bot::new("127.0.0.1", 43594, ".", ".");
    crate::tables_live::attach_live_tables(&mut bot);
    bot.world.level = 0;
    let (root, data) = test_roots();
    let zip = root.join("lostcity/engine/data/pack/.cache/maps-server.zip");
    let gametypes = std::fs::read_to_string(data.join("gametypes.json")).expect("gametypes");
    let overrides = std::fs::read_to_string(data.join("nav_overrides.json")).expect("overrides");
    let defs = lifescape_nav::loctypes::parse_loctypes(&gametypes, &overrides).expect("loctypes");
    let world = lifescape_nav::static_world::StaticWorld::open(&zip, defs).expect("static world");
    let zones = lifescape_nav::f2p::load_zones(&root.join("lostcity/content/maps/free2play.csv")).expect("f2p");
    world.set_f2p(zones);
    let tables = std::sync::Arc::new(lifescape_nav::tables::Tables::load(&data).expect("tables"));
    let version = format!("test-served-{socket_tag}");
    let service = lifescape_nav::service::Service::start(
        lifescape_nav::service::Snapshot::new(world, tables, version.clone()),
        &lifescape_nav::service::test_socket(socket_tag),
        1,
    )
    .expect("service starts");
    bot.plan_client = Some(lifescape_nav::service::PlanClient::new(service.socket_path(), socket_tag));
    bot.plan_data_version = Some(version);
    bot.last_keepalive = Some(std::time::Instant::now());
    (bot, service)
}

// -- real scripts --------------------------------------------------------

struct Hello;
impl Script for Hello {
    fn name(&self) -> &'static str {
        "hello"
    }
    fn run(&self, bot: &mut Bot, _args: &[String]) -> ScriptResult {
        bot.intend("saying hello");
        bot.say("hello lifescape")?;
        bot.idle()?;
        for frame in bot.pump(25)? {
            if frame.name == "MESSAGE_GAME" {
                bot.log(&format!("game message: {}", String::from_utf8_lossy(&frame.body)));
            } else {
                bot.log(&format!("recv {} ({}) len={}", frame.name, frame.opcode, frame.body.len()));
            }
        }
        Ok(0)
    }
}

pub(crate) fn parse_target(args: &[String]) -> Result<(i32, i32, i32), ScriptError> {
    if args.len() < 2 {
        return Err(ScriptError::Usage("goto|walkto <x> <z> [level]".to_string()));
    }
    let parse = |slot: usize| args.get(slot).and_then(|text| text.parse::<i32>().ok()).ok_or_else(|| ScriptError::Usage("goto|walkto <x> <z> [level]".to_string()));
    Ok((parse(0)?, parse(1)?, args.get(2).and_then(|text| text.parse::<i32>().ok()).unwrap_or(0)))
}

struct Goto;
impl Script for Goto {
    fn name(&self) -> &'static str {
        "goto"
    }
    fn run(&self, bot: &mut Bot, args: &[String]) -> ScriptResult {
        let (x, z, level) = parse_target(args)?;
        bot.log(&format!("goto ({x},{z},{level}) from {}", lifescape_sdk::logline::pos_lxz(bot.position())));
        bot.travel_to(lifescape_sdk::plan::Tile { x, z, level })?;
        bot.log(&format!("arrived {}", lifescape_sdk::logline::pos_lxz(bot.position())));
        Ok(0)
    }
}

struct Walkto;
impl Script for Walkto {
    fn name(&self) -> &'static str {
        "walkto"
    }
    fn run(&self, bot: &mut Bot, args: &[String]) -> ScriptResult {
        let (x, z, level) = parse_target(args)?;
        bot.log(&format!("from {} to {x},{z},{level}", lifescape_sdk::logline::pos_lxz(bot.position())));
        bot.walk_to(x, z, level, 9000)?;
        bot.log(&format!("arrived {} (target {x},{z})", lifescape_sdk::logline::pos_lxz(bot.position())));
        Ok(0)
    }
}

struct DebugWalk;
impl Script for DebugWalk {
    fn name(&self) -> &'static str {
        "debug_walk"
    }
    fn run(&self, bot: &mut Bot, args: &[String]) -> ScriptResult {
        let (x, z, level) = parse_target(args)?;
        for line in bot.debug_walk(x, z, level).lines {
            bot.log(&format!("{line}"));
        }
        Ok(0)
    }
}

// -- registry ---------------------------------------------------------------

/// Every launchable script name.
pub fn names() -> Vec<&'static str> {
    vec![
        "cook", "bake_bread", "cook_meals", "fishing", "mining", "woodcut", "melee", "ranged", "magic", "curse", "firemaking", "cut_gems",
        "equip", "leatherwork", "stringing", "mix", "alchemy", "superheat", "enchant_teleport", "ground_pickup", "shear",
        "milk", "telegrab_wine", "runecraft", "smelt", "smith", "picking", "fill_water",
        "mill_grain", "essence_run", "spin", "pottery", "smelt_jewelry", "dye", "bury_loot", "dialogue_buy", "market", "tutorial",
        "quest_black_knights_fortress", "quest_cooks_assistant", "quest_demon_slayer",
        "quest_dorics_quest", "quest_dragon_slayer", "quest_ernest_the_chicken",
        "quest_goblin_diplomacy", "quest_imp_catcher", "quest_knights_sword",
        "quest_pirates_treasure", "quest_prince_ali_rescue", "quest_restless_ghost",
        "quest_romeo_and_juliet", "quest_rune_mysteries", "quest_sheep_shearer",
        "quest_shield_of_arrav", "quest_vampire_slayer", "quest_witchs_potion",
        "rescue_maze", "rescue_mime", "rescue_cube", "rescue_down", "rescue_greet", "rescue_fallback",
        "check_transitions", "check_doors", "check_routes", "check_dispose", "goto", "walkto", "walktour",
        "bank_deposit", "drop", "debug_walk", "trade_swap", "quest_reset", "reset_quests",
        "give", "hello", "probe_transitions",
    ]
}

// Dispatch table: every name in `names()` resolves here, unknown names do
// not. Wrapping keeps one match: the table below is the dispatch.

type Runner = fn(&mut Bot, &[String]) -> ScriptResult;

fn runner(name: &str) -> Option<Runner> {
    match name {
        "hello" => Some(|bot, args| Hello.run(bot, args)),
        "goto" => Some(|bot, args| Goto.run(bot, args)),
        "walkto" => Some(|bot, args| Walkto.run(bot, args)),
        "debug_walk" => Some(|bot, args| DebugWalk.run(bot, args)),
        "fishing" => Some(|bot, args| activities::fishing::run_fishing(bot, args)),
        "cook" => Some(|bot, args| activities::cook::run_cook(bot, args)),
        "bake_bread" => Some(|bot, args| activities::bake_bread::run_bake_bread(bot, args)),
        "cook_meals" => Some(|bot, args| activities::cook_meals::run_cook_meals(bot, args)),
        "mining" => Some(|bot, args| activities::mining::run_mining(bot, args)),
        "woodcut" => Some(|bot, args| activities::woodcut::run_woodcut(bot, args)),
        "melee" => Some(|bot, args| activities::melee::run_melee(bot, args)),
        "ranged" => Some(|bot, args| activities::ranged_style::run_ranged(bot, args)),
        "magic" => Some(|bot, args| activities::magic_style::run_magic(bot, args)),
        "curse" => Some(|bot, args| activities::curse::run_curse(bot, args)),
        "firemaking" => Some(|bot, args| activities::firemaking::run_firemaking(bot, args)),
        "cut_gems" => Some(|bot, args| activities::cut_gems::run_cut_gems(bot, args)),
        "equip" => Some(|bot, args| activities::equip::run_equip(bot, args)),
        "leatherwork" => Some(|bot, args| activities::leatherwork::run_leatherwork(bot, args)),
        "stringing" => Some(|bot, args| activities::stringing::run_stringing(bot, args)),
        "alchemy" => Some(|bot, args| activities::alchemy::run_alchemy(bot, args)),
        "superheat" => Some(|bot, args| activities::superheat::run_superheat(bot, args)),
        "enchant_teleport" => Some(|bot, args| activities::enchant_teleport::run_enchant_teleport(bot, args)),
        "ground_pickup" => Some(|bot, args| activities::ground_pickup::run_ground_pickup(bot, args)),
        "shear" => Some(|bot, args| activities::shear::run_shear(bot, args)),
        "milk" => Some(|bot, args| activities::milk::run_milk(bot, args)),
        "telegrab_wine" => Some(|bot, args| activities::telegrab_wine::run_telegrab_wine(bot, args)),
        "runecraft" => Some(|bot, args| activities::runecraft::run_runecraft(bot, args)),
        "smelt" => Some(|bot, args| activities::smelt::run_smelt(bot, args)),
        "smith" => Some(|bot, args| activities::smith::run_smith(bot, args)),
        "picking" => Some(|bot, args| activities::picking::run_picking(bot, args)),
        "fill_water" => Some(|bot, args| activities::fill_water::run_fill_water(bot, args)),
        "mill_grain" => Some(|bot, args| activities::mill_grain::run_mill_grain(bot, args)),
        "essence_run" => Some(|bot, args| activities::essence_run::run_essence_run(bot, args)),
        "spin" => Some(|bot, args| activities::spin::run_spin(bot, args)),
        "pottery" => Some(|bot, args| activities::pottery::run_pottery(bot, args)),
        "smelt_jewelry" => Some(|bot, args| activities::smelt_jewelry::run_smelt_jewelry(bot, args)),
        "mix" => Some(|bot, args| activities::mix::run_mix(bot, args)),
        "dye" => Some(|bot, args| activities::dye::run_dye(bot, args)),
        "bury_loot" => Some(|bot, args| activities::bury_loot::run_bury_loot(bot, args)),
        "dialogue_buy" => Some(|bot, args| activities::dialogue_buy::run_dialogue_buy(bot, args)),
        "market" => Some(|bot, args| activities::market::run_market(bot, args)),
        "tutorial" => Some(|bot, args| tutorial::run_tutorial(bot, args)),
        "quest_black_knights_fortress" => Some(|bot, args| quests::b::run_quest("blackknight", bot, args)),
        "quest_cooks_assistant" => Some(|bot, args| quests::a::run_quest("cook", bot, args)),
        "quest_demon_slayer" => Some(|bot, args| quests::b::run_quest("demon", bot, args)),
        "quest_dorics_quest" => Some(|bot, args| quests::a::run_quest("doric", bot, args)),
        "quest_dragon_slayer" => Some(|bot, args| quests::b::run_quest("dragon", bot, args)),
        "quest_ernest_the_chicken" => Some(|bot, args| quests::a::run_quest("haunted", bot, args)),
        "quest_goblin_diplomacy" => Some(|bot, args| quests::a::run_quest("gobdip", bot, args)),
        "quest_imp_catcher" => Some(|bot, args| quests::a::run_quest("imp", bot, args)),
        "quest_knights_sword" => Some(|bot, args| quests::b::run_quest("squire", bot, args)),
        "quest_pirates_treasure" => Some(|bot, args| quests::b::run_quest("hunt", bot, args)),
        "quest_prince_ali_rescue" => Some(|bot, args| quests::b::run_quest("prince", bot, args)),
        "quest_restless_ghost" => Some(|bot, args| quests::b::run_quest("priest", bot, args)),
        "quest_romeo_and_juliet" => Some(|bot, args| quests::a::run_quest("romeojuliet", bot, args)),
        "quest_rune_mysteries" => Some(|bot, args| quests::a::run_quest("runemysteries", bot, args)),
        "quest_sheep_shearer" => Some(|bot, args| quests::a::run_quest("sheep", bot, args)),
        "quest_shield_of_arrav" => Some(|bot, args| quests::b::run_quest("blackarmgang", bot, args)),
        "quest_vampire_slayer" => Some(|bot, args| quests::b::run_quest("vampire", bot, args)),
        "quest_witchs_potion" => Some(|bot, args| quests::a::run_quest("hetty", bot, args)),
        "rescue_maze" => Some(|bot, args| rescues::run_rescue("maze", bot, args)),
        "rescue_mime" => Some(|bot, args| rescues::run_rescue("mime", bot, args)),
        "rescue_cube" => Some(|bot, args| rescues::run_rescue("cube", bot, args)),
        "rescue_down" => Some(|bot, args| rescues::run_rescue("down", bot, args)),
        "rescue_greet" => Some(|bot, args| rescues::run_rescue("greet", bot, args)),
        "rescue_fallback" => Some(|bot, args| rescues::run_rescue("fallback", bot, args)),
        "check_transitions" => Some(|bot, args| devtools::run_devtool("check_transitions", bot, args)),
        "probe_transitions" => Some(|bot, args| devtools::run_devtool("probe_transitions", bot, args)),
        "check_doors" => Some(|bot, args| devtools::run_devtool("check_doors", bot, args)),
        "check_routes" => Some(|bot, args| devtools::run_devtool("check_routes", bot, args)),
        "check_dispose" => Some(|bot, args| devtools::run_devtool("check_dispose", bot, args)),
        "walktour" => Some(|bot, args| devtools::run_devtool("walktour", bot, args)),
        "bank_deposit" => Some(|bot, args| devtools::run_devtool("bank_deposit", bot, args)),
        "drop" => Some(|bot, args| devtools::run_devtool("drop", bot, args)),
        "trade_swap" => Some(|bot, args| devtools::run_devtool("trade_swap", bot, args)),
        "quest_reset" => Some(|bot, args| devtools::run_devtool("quest_reset", bot, args)),
        "reset_quests" => Some(|bot, args| devtools::run_devtool("reset_quests", bot, args)),
        "give" => Some(|bot, args| devtools::run_devtool("give", bot, args)),
        _ => None,
    }
}

/// Run one script by registry name. Unknown names report errors;
/// nothing falls back silently.
pub fn run(name: &str, bot: &mut Bot, args: &[String]) -> ScriptResult {
    match runner(name) {
        Some(execute) => {
            // A bot left on Karamja without the fare back earns it first
            // (`kit::stranded`): every walk off the island needs it. The
            // island is part of the map (user 2026-11-16): a run starting
            // there works there, its walks sail when they must.
            if guards_the_fare(name) {
                kit::stranded::earn_fare_if_stranded(bot)?;
            }
            // A need the bot holds only under its own market locks names
            // the lock (`locked:<object>`, plan P5): the brain withdraws
            // the listing, never buys it again.
            match execute(bot, args) {
                Err(ScriptError::Blocked { missing }) => Err(ScriptError::Blocked { missing: kit::locked::tag_locked(bot, missing) }),
                other => other,
            }
        }
        None => Err(ScriptError::Usage(format!("unknown script {name:?}"))),
    }
}

/// Runs the stranded-fare guard precedes: everything but the rescues,
/// the tutorial and the dev tools (they act where they stand).
fn guards_the_fare(name: &str) -> bool {
    const DEV_TOOLS: [&str; 15] = [
        "check_transitions", "probe_transitions", "check_doors", "check_routes", "walktour", "bank_deposit", "drop",
        "trade_swap", "quest_reset", "reset_quests", "give", "goto", "walkto", "debug_walk", "hello",
    ];
    !(name.starts_with("rescue_") || name.starts_with("tutorial") || name.starts_with("probe_") || name.starts_with("check_") || DEV_TOOLS.contains(&name))
}

#[cfg(test)]
mod tests {
    use super::names;

    /// The boat and dialogue orders (Karamja, user goal 2026-11-13): a
    /// `boat` site order and a `dialogue:buy` leg parse in their scripts.
    #[test]
    fn boat_and_dialogue_orders_parse_in_their_scripts() {
        use lifescape_planner::model::{Node, NodeKind};
        let mut lobster = Node::new("n7", NodeKind::ObtainItems { item: "raw_lobster".to_string(), count: 100 }, Vec::new(), 100);
        lobster.site = Some((2924, 3178, 0));
        lobster.boat = true;
        let (script, args) = lifescape_planner::mapping::map_method("farm:raw_lobster", &lobster, None).expect("farm maps");
        assert!(args.contains(&"boat".to_string()), "{args:?}");
        let spec = crate::kit::cycle::parse_order(names().into_iter().find(|name| *name == script).expect("registered"), &args).expect("parses");
        assert!(spec.allow_boat && !spec.allow_paid, "{args:?}");
        let mut kebab = Node::new("n8", NodeKind::ObtainItems { item: "kebab".to_string(), count: 5 }, Vec::new(), 5);
        kebab.site = Some((3272, 3182, 0));
        kebab.toll = true;
        let (script, args) = lifescape_planner::mapping::map_method("dialogue:buy", &kebab, None).expect("dialogue maps");
        assert_eq!(script, "dialogue_buy");
        let spec = crate::kit::cycle::parse_order("dialogue_buy", &args).expect("dialogue_buy parses");
        assert_eq!((spec.resource.first().map(String::as_str), spec.targets.want_count, spec.allow_paid), (Some("kebab"), Some(5), true), "{args:?}");
    }

    #[test]
    fn registry_covers_legacy_scripts() {
        // all supervised entry points, checked against names().
        for name in [
            "cook", "fishing", "mining", "woodcut", "melee", "market", "tutorial",
            "quest_cooks_assistant", "quest_dragon_slayer", "rescue_maze",
            "rescue_mime", "rescue_cube", "rescue_down", "rescue_greet", "rescue_fallback",
            "check_transitions", "check_doors", "check_routes", "goto",
            "walkto", "walktour", "bank_deposit", "drop", "debug_walk",
            "trade_swap", "quest_reset", "reset_quests", "give", "hello",
            "probe_transitions",
        ] {
            assert!(names().contains(&name), "registry misses {name}");
        }
        assert_eq!(names().len(), 78, "mix joined the registry");
    }

    #[test]
    fn every_name_dispatches() {
        for name in names() {
            assert!(super::runner(name).is_some(), "registry name {name} has no runner");
        }
        assert!(super::runner("nope").is_none(), "unknown names must not dispatch");
    }

    /// Size plafonds (std only, no new dependency): D60 caps per
    /// activity file (< 250 harvest, < 120 cook, < 150 melee, < 200
    /// other activities, tests excluded), kit bricks < 500. Quests and
    /// legacy move verbatim and keep only the file rule (< 1000 total).
    /// Code = non-blank, non-comment lines outside `#[cfg(test)]`.
    #[test]
    fn plafonds_hold_for_activities_bricks_and_files() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut over = Vec::new();
        for dir in ["kit", "activities", "quests", "legacy"] {
            let entries = std::fs::read_dir(root.join(dir)).expect("scripts subdir lists");
            let mut names: Vec<String> = Vec::new();
            for entry in entries {
                let name = entry.expect("dir entry").file_name().to_string_lossy().into_owned();
                if name.ends_with(".rs") {
                    names.push(name);
                }
            }
            names.sort();
            for name in names {
                if name == "mod.rs" {
                    continue;
                }
                let text = std::fs::read_to_string(root.join(dir).join(&name)).expect("brick reads");
                let total = text.lines().count();
                let mut code = 0usize;
                let mut in_test = false;
                for line in text.lines() {
                    let trimmed = line.trim();
                    if trimmed == "#[cfg(test)]" {
                        in_test = true;
                    }
                    if !in_test && !trimmed.is_empty() && !trimmed.starts_with("//") {
                        code += 1;
                    }
                }
                // D60 activity caps (tests excluded): harvest (fishing,
                // mining, woodcut) < 250, cook < 120, melee < 150; other
                // activities keep the old declaration cap (< 200). Kit
                // bricks stay focused (< 500); quests and legacy moved
                // verbatim.
                let limit = match dir {
                    "activities" => match name.as_str() {
                        "fishing.rs" | "mining.rs" | "woodcut.rs" => 250,
                        "cook.rs" => 120,
                        "melee.rs" => 150,
                        _ => 200,
                    },
                    "kit" => 500,
                    _ => usize::MAX,
                };
                if code >= limit {
                    over.push(format!("{dir}/{name}: {code} code lines (limit {limit})"));
                }
                if total >= 1000 {
                    over.push(format!("{dir}/{name}: {total} total lines (limit 1000)"));
                }
            }
        }
        assert!(over.is_empty(), "plafond dépassé:\n{}", over.join("\n"));
    }
}

#[cfg(test)]
mod error_kind_tests {
    use super::*;

    #[test]
    fn type_kind_and_detail_per_variant() {
        let sdk = ScriptError::Sdk(Error::Timeout("walk timed out".into()));
        assert_eq!((sdk.type_name(), sdk.kind(), sdk.detail().as_str()), ("Sdk", "Timeout", "walk timed out"));
        assert_eq!(sdk.to_string(), "timeout: walk timed out");
        let usage = ScriptError::Usage("bad arg".into());
        assert_eq!((usage.type_name(), usage.kind(), usage.to_string().as_str()), ("Usage", "Usage", "usage: bad arg"));
        let failed = ScriptError::Failed("no axe".into());
        assert_eq!((failed.kind(), failed.detail().as_str(), failed.to_string().as_str()), ("Failed", "no axe", "failed: no axe"));
        let stuck = ScriptError::Failed("no progress: 4800 logs".into());
        assert_eq!((stuck.type_name(), stuck.kind()), ("Failed", "no_progress"));
        let blocked = ScriptError::Blocked { missing: vec!["axe".into()] };
        assert_eq!((blocked.kind(), blocked.detail().as_str()), ("Blocked", "axe"));
        assert_eq!(blocked.to_string(), "blocked, missing: axe");
    }

    #[test]
    fn an_sdk_error_is_never_printed_with_a_second_type() {
        let error = ScriptError::Sdk(Error::StepRefused("wanted (1,2,0)".into()));
        assert_eq!(error.to_string(), "step refused: wanted (1,2,0)");
        assert!(!error.to_string().contains("sdk"));
    }
}

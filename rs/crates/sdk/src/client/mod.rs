//! Bot core: connection lifecycle, tick pump and live snapshots.
//!
//! Movement and actions live in sibling modules; this module owns the
//! session (login, pump, snapshot, close).

pub mod actions;
pub mod approach;
pub mod bank;
pub mod coin_ledger;
pub mod item_ledger;
pub mod run_events;
pub mod cost_cache;
pub mod design;
pub mod door_leaf;
pub mod doors;
pub mod exchange;
pub mod loc_stands;
pub mod locks;
pub mod movement;
pub mod nav_remote;
pub mod service_wait;
pub mod snapshot_view;
pub mod social;
pub mod static_cache;
pub mod travel;
pub mod travel_custom;
pub mod travel_dossier;
pub mod travel_fare;
pub mod travel_here;
pub mod travel_hook;
pub mod travel_pause;
pub mod travel_settle;
pub mod travel_door_watch;

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::collision::{CollisionMap, MapPack};
use crate::connection::{Connection, Frame};
use crate::error::{Error, Result};
use crate::tables::{NOTABLES, Tables};
use crate::world::World;

/// Called with the live bot at the end of every successful `pump`.
/// The session worker installs one to publish heartbeat + route while a
/// script runs; `None` (default) keeps the SDK dependency-free and silent.
/// Must never pump: it runs with the bot already borrowed. Returning
/// false aborts the pump with `Error::Interrupted` (operator unload/close).
pub type PumpHook = Arc<dyn Fn(&mut Bot) -> bool + Send + Sync>;

/// Inline-pause gate, run at the end of every successful `pump` after the
/// hook. The session worker installs one: when a random event is pending
/// it runs the mapped rescue on this same thread and bot, then the caller
/// loop resumes where it was. Returning false aborts the pump with
/// `Error::Interrupted` (operator unload/close). `None` by default.
pub type PauseGate = Arc<dyn Fn(&mut Bot) -> bool + Send + Sync>;

pub use snapshot_view::Snapshot;

const KEEPALIVE_TICKS: u64 = 50;
/// Wall-clock twin of the tick keepalive: tick intake can stall behind a
/// slow drain, and the server counts silence in its own ticks. Whichever
/// fires first keeps the session alive.
const KEEPALIVE_WALL: Duration = Duration::from_secs(3);
const DRAIN_PER_PUMP: usize = 256;
/// Frame bound of one `catch_up`: a 45-tick backlog is a few hundred
/// frames; the bound only guards a server that never stops talking.
const CATCH_UP_CAP: usize = 4096;
/// Trail marks kept for the failure dossier (one per moved/ticked pump).
const TRAIL_CAP: usize = 256;

pub use crate::logline::LineSink;

/// High-level bot: login, pump ticks, act, read live state.
pub struct Bot {
    conn: Connection,
    /// Where formatted log lines go (the session's buffered sink); `None`
    /// prints them on stdout (CLI, devtools, tests).
    line_sink: Option<LineSink>,
    /// Live state, fed by every pumped frame. Scripts read it directly.
    pub world: World,
    /// Last intention shown by the orchestrator (`intend`).
    pub intent: String,
    pub username: String,
    host: String,
    port: u16,
    pack_dir: String,
    key_path: String,
    /// Last movement tick: public so offline tests can prime it (a bot
    /// that just sent needs no keepalive to plan purely).
    pub last_send_tick: u64,
    /// Last keepalive wall time: intake lag must not stretch the silence
    /// the server sees past its 100-tick timeout.
    pub last_keepalive: Option<Instant>,
    /// Current leg route, published for spectators.
    pub route: Vec<(i32, i32)>,
    pub route_target: Option<(i32, i32)>,
    /// Game-table lookups (names, sizes, component ids). `NOTABLES` by
    /// default: every lookup misses, NPC size falls back to 1.
    pub tables: Tables,
    /// Full collision map, painted square by square as the session
    /// explores (see `ensure_area`). Starts empty: unknown tiles read
    /// as blocked until their square loads. `travel_to` plans on the
    /// static world; this map carries live door states for execution.
    pub collision: CollisionMap,
    /// Openable blocking locs seen while painting, by tile. The router
    /// plans through them; the walker clicks the ones it must cross.
    /// Toll gates live here too but stay shut unless `allow_paid` is set.
    pub doors: HashMap<(i32, i32, i32), (u16, u8, u8)>,
    /// Tiles from `doors` whose opening charges a toll.
    pub toll_gates: HashSet<(i32, i32, i32)>,
    /// Doors already opened and verified live by the current `approach`
    /// call. A second encounter in the same call fails fast instead of
    /// re-clicking dynamic state. Cleared on entry of the outermost
    /// `approach`; nested door-stand approaches share it via
    /// `approach_depth`.
    pub approach_opened: HashSet<(i32, i32, i32)>,
    pub approach_depth: u32,
    /// Ground objects the server refused to hand over this session
    /// (`(obj, x, z, level)`, "I can't reach that!" from every side):
    /// `take` skips them instead of re-clicking after every kill (live
    /// 2026-11-12: an egg past the Port Sarim pen fence, ~340 refused
    /// clicks in 10 min). Memory only, gone with the session.
    pub unreachable_objs: HashSet<(u16, i32, i32, i32)>,
    /// Ground objects (debug names) the run never picks up: worth less
    /// than the ticks of the pickup at the bot's own rate (plan marché
    /// M5, the brain's `--skip-loot`). Set per run by the script.
    pub loot_skip: HashSet<String>,
    /// Market locks pushed by the daemon (see `locks`): bank withdrawals
    /// never take the part promised to open orders, outside a trade.
    pub locks: locks::SharedLocks,
    /// Opt-in to paid paths (toll gates). Default false: routing and bank
    /// choice stay on the free side of every fence.
    pub allow_paid: bool,
    /// Coins a paid run keeps in the pack (the fares are taken from the
    /// inventory), decided by the planned routes (`route_fare`): the
    /// toll doors and fare edges of the trip, 0 for a free one (user
    /// 2026-11-17). 0 outside paid runs; bank trips refill to it.
    pub fare_reserve: u32,
    /// Coins an UNPAID trip (a shop sale behind the Karamja boat) keeps in
    /// the pack across a market pause: the banking after the trades gives
    /// them back (`toll::fare_back`). 0 outside such a trip.
    pub trip_fare_hold: u32,
    /// Bank tile `fare_reserve` was last priced from (bank → site →
    /// bank): a bank trip from another bank prices it again.
    pub fare_bank: Option<(i32, i32, i32)>,
    /// Opt-in to NPC shop purchases. Default true; a constrained task
    /// (`TaskSpec.allow_shop`) clears it and the buy paths refuse loud
    /// instead of spending, so the run reports blocked, never broke.
    pub allow_shop: bool,
    /// Combat style the running script trains (`melee`, `ranged`,
    /// `magic`): the gear kit scores bows/arrows or staves for it and the
    /// fight loop casts instead of clicking attack. Script state, never
    /// sent anywhere.
    pub combat_style: String,
    /// Spell a magic run casts (`--spell`, the planner sized its runes):
    /// `None` = the strongest damage spell the pack funds. Script state,
    /// set by every magic run, never sent anywhere.
    pub combat_spell: Option<String>,
    /// Combat intent of a magic run (`--best-spell`, user 2026-11-20):
    /// the fight casts the strongest damage spell the level and the runes
    /// allow, the next one down when they run out (`combat_spell` then
    /// names the spell cast last); false: `combat_spell` exactly. Script
    /// state, never sent anywhere.
    pub combat_spell_best: bool,
    /// Opt-in to hunter zones (tree spots near aggressive NPCs). Default
    /// false: spots within range of something that would attack us are
    /// skipped.
    pub allow_wild: bool,
    /// Pack index for lazy map loading. `None` means no live painting:
    /// collision stays as streamed and `ensure_area` is a no-op.
    pub maps: Option<MapPack>,
    /// Static collision for the planner, wired by the session at open.
    /// `travel_to` refuses loud without it: no plan, no walk.
    pub nav_world: Option<Arc<lifescape_nav::static_world::StaticWorld>>,
    /// Planner tables (transitions, verdicts, door rules), wired by the
    /// session at open alongside `nav_world`.
    pub nav_tables: Option<Arc<lifescape_nav::tables::Tables>>,
    /// Pathfinding service handle (daemon IPC). `None` or a dead/refusing
    /// service means every plan fails loud with `nav-down`: never a local
    /// plan, the failure stays visible in the logs.
    pub plan_client: Option<lifescape_nav::service::PlanClient>,
    /// Danger squares for this bot's combat level (scripts arm them from
    /// gamedata, `kit::danger::arm`): every plan request carries them so
    /// routes avoid hunters (`NavOptions::danger`).
    pub nav_danger: Vec<lifescape_nav::plan::DangerZone>,
    /// Site the brain assigned to this run (x, z, level): gather pickers
    /// only consider resources around it (`--site`, kit::cycle).
    pub assigned_site: Option<(i32, i32, i32)>,
    /// The brain's next site for the same resource (`--alt-site`): when
    /// every node of `assigned_site` is depleted, the gatherer compares
    /// the walk there with the respawn wait (`kit::deplete`).
    pub alternative_site: Option<(i32, i32, i32)>,
    /// Data version sent with submits (set once at session open).
    pub plan_data_version: Option<String>,
    /// Served `wants` tags pinned by version: options build without
    /// tables and without a second round-trip while the version holds.
    pub(crate) wants_cache: Option<(String, Vec<String>)>,
    /// Static service answers pinned by version (`static_cache`): door
    /// defs, tile flags, F2P, toll lists, static loc lists, walk costs.
    pub(crate) static_cache: static_cache::StaticCache,
    /// E14 walk-cost counters (remote calls vs in-batch duplicates).
    pub(crate) cost_stats: cost_cache::CostStats,
    /// Last positions with their tick, oldest first, capped
    /// (`TRAIL_CAP`): the failure dossier ships the last 50.
    pub trail: Vec<(u64, i32, i32, i32)>,
    /// Heartbeat hook, installed by the session worker (default: none).
    pub on_pump: Option<PumpHook>,
    /// Coin flows of the session, attributed by action (`coin_ledger`).
    pub coin_ledger: coin_ledger::CoinLedger,
    /// Every carried object's flows, attributed the same way plus the
    /// skill and death causes (`item_ledger`).
    pub item_ledger: item_ledger::ItemLedger,
    /// `(world.inv_rev, coins carried)` of the last full `observe_ledgers`
    /// pass: while the inventories keep that revision the carried coins
    /// and the pack are not rebuilt.
    ledger_seen: Option<(u64, u32)>,
    /// Casts, kills and damage of the session (`run_events`).
    pub run_events: run_events::RunEvents,
    /// Inline-pause gate, installed by the session worker (default: none).
    pub pause_gate: Option<PauseGate>,
    /// True while a hand-added edge rides (talk, sail, gangplank): the
    /// pump skips `pause_gate` (`with_pause_held`).
    pub pause_held: bool,
    /// Pause ticks already billed to market pauses (and only those): the
    /// engagement budget counts work ticks, so the cycle subtracts this
    /// counter from the wall-clock tick delta. Advanced by the session
    /// pause gate around the inline market run, never by scripts.
    pub pause_ticks: u64,
    /// Start tick of the market pause in flight (`begin_pause`), cleared
    /// by `note_pause`: the budget hook bills the running pause as pause,
    /// never as work (live 2026-11-13: a 1500-tick fill run killed its
    /// own inline delivery at the square, deal `timeout`).
    pub pause_since: Option<u64>,
    /// Market pauses finished so far (`note_pause`): a trip whose plan
    /// spans one replans from where the pause left the bot.
    pub pauses_done: u64,
    /// `UNSET_MAP_FLAG` frames received: the server's word that it
    /// dropped or stopped our walk (MOVE while delayed, `p_stopaction`,
    /// walk done). `await_leg` reads it to resend a cancelled leg.
    pub walk_cancels: u64,
    /// Zone label for log stamps (`zones::zone_name`), refreshed by the
    /// pump hook; "?" when unknown. Never a silent fallback: the "?" shows.
    pub zone_label: String,
    /// Auto-run latch: set when energy hits full, held while it drains,
    /// released at empty. Two thresholds so the run flag never flaps
    /// around one (walk legs read it through `want_run`).
    pub run_latch: bool,
    /// Bank interfaces opened by this session (`open_bank` that saw the
    /// bank stream). Read as a delta by the task report and the kit's
    /// progress guard: a loop that opens the bank again and again without
    /// producing anything is a silent loop, never a normal rhythm.
    pub bank_opens: u64,
    /// Part of `bank_opens` made while a market pause was in flight (the
    /// delivery's own deposits and withdrawals, never the script's).
    pub pause_bank_opens: u64,
}

impl Bot {
    pub fn new(host: &str, port: u16, pack_dir: &str, key_path: &str) -> Bot {
        Bot {
            line_sink: None,
            conn: Connection::new(Duration::from_secs(10)),
            world: World::new(),
            intent: String::new(),
            username: String::new(),
            host: host.to_string(),
            port,
            pack_dir: pack_dir.to_string(),
            key_path: key_path.to_string(),
            last_send_tick: 0,
            last_keepalive: None,
            route: Vec::new(),
            route_target: None,
            tables: NOTABLES,
            collision: CollisionMap::new(),
            doors: HashMap::new(),
            toll_gates: HashSet::new(),
            approach_opened: HashSet::new(),
            unreachable_objs: HashSet::new(),
            loot_skip: HashSet::new(),
            locks: std::sync::Arc::new(std::sync::Mutex::new(locks::Locks::default())),
            approach_depth: 0,
            allow_paid: false,
            fare_reserve: 0,
            trip_fare_hold: 0,
            fare_bank: None,
            allow_shop: true,
            combat_style: "melee".to_string(),
            combat_spell: None,
            combat_spell_best: false,
            allow_wild: false,
            maps: None,
            nav_world: None,
            nav_tables: None,
            plan_client: None,
            nav_danger: Vec::new(),
            assigned_site: None,
            alternative_site: None,
            plan_data_version: None,
            wants_cache: None,
            static_cache: static_cache::StaticCache::default(),
            cost_stats: cost_cache::CostStats::default(),
            trail: Vec::new(),
            on_pump: None,
            coin_ledger: coin_ledger::CoinLedger::default(),
            item_ledger: item_ledger::ItemLedger::default(),
            ledger_seen: None,
            run_events: run_events::RunEvents::default(),
            pause_gate: None,
            pause_held: false,
            pause_ticks: 0,
            pause_since: None,
            pauses_done: 0,
            walk_cancels: 0,
            zone_label: "?".to_string(),
            run_latch: false,
            bank_opens: 0,
            pause_bank_opens: 0,
        }
    }

    /// Attach live game tables (names, sizes, component ids). The SDK
    /// stays usable without them; lookups just miss.
    pub fn with_tables(mut self, tables: Tables) -> Bot {
        self.tables = tables;
        self
    }

    pub fn position(&self) -> (i32, i32, i32) {
        self.world.position()
    }

    /// Positions kept for the failure dossier: one mark per pump that
    /// moved or ticked, oldest first. Caps at `TRAIL_CAP`.
    pub(crate) fn note_trail(&mut self) {
        let mark = (self.world.ticks, self.world.x, self.world.z, self.world.level);
        if self.trail.last().is_some_and(|last| *last == mark) {
            return;
        }
        self.trail.push(mark);
        if self.trail.len() > TRAIL_CAP {
            let drop = self.trail.len() - TRAIL_CAP;
            self.trail.drain(..drop);
        }
    }

    /// Log in, retrying while the server still holds the previous session.
    /// Attempts and spacing are a process guard in seconds: ticks are
    /// frozen outside a connection, so no tick bound can apply here.
    /// The wait grows instead of hammering at a fixed period: the name
    /// frees when the old session logs out, and a fixed retry resonates
    /// with the 100-tick silence reap.
    pub fn login(&mut self, username: &str, password: Option<&str>) -> Result<()> {
        self.username = username.to_string();
        let password = password.unwrap_or(username).to_string();
        let mut last: Error = Error::Login("no attempt".to_string());
        for attempt in 0u32..15 {
            self.conn.close();
            self.conn.connect(&self.host, self.port)?;
            match self.conn.login(&self.username, &password, &self.pack_dir, &self.key_path, 274) {
                Ok(_) => {
                    // Fresh live state. The worker holds no static map (the
                    // service owns it); kept locs only matter to offline
                    // and direct tools that paint locally.
                    let static_locs = std::mem::take(&mut self.world.static_locs);
                    // The last known bank survives a relogin (only a bank
                    // visit changes it); a first login seeds it from the
                    // account save the server just loaded.
                    let bank_com = (self.tables.com_id)("bank_main:inv");
                    let mut closed = std::mem::take(&mut self.world.inv_closed);
                    if let Some(open_bank) = bank_com.and_then(|com| self.world.inv.remove(&com).map(|items| (com, items))) {
                        closed.insert(open_bank.0, open_bank.1);
                    }
                    closed.retain(|com, _| Some(*com) == bank_com);
                    self.world = World::new();
                    self.world.static_locs = static_locs;
                    self.world.inv_closed = closed;
                    self.world.touch_inv();
                    self.seed_bank_from_save();
                    self.last_send_tick = 0;
                    self.last_keepalive = None;
                    self.drain_startup()?;
                    self.intend("connected");
                    return Ok(());
                }
                Err(Error::Login(message)) if message.contains("already logged in") => {
                    last = Error::Login(message);
                    std::thread::sleep(Self::relogin_backoff(attempt));
                }
                Err(other) => return Err(other),
            }
        }
        Err(last)
    }

    /// Seeds the last known bank from the account save when this session
    /// never saw it: the server loads that file at login, so it is the
    /// truth until the first bank visit retransmits. A missing save (other
    /// server dir, fresh account) leaves the bank unknown, as before.
    fn seed_bank_from_save(&mut self) {
        let Some(bank_com) = (self.tables.com_id)("bank_main:inv") else { return };
        if self.world.inv_known(bank_com).is_some() {
            return;
        }
        if let Some(save) = crate::save::load_account(&self.username, None) {
            self.world.seed_closed_inv(bank_com, &save.bank);
        }
    }

    /// Reconnect after a dropped connection (bounded, process-guard sleep).
    pub fn relogin(&mut self) -> Result<()> {
        self.conn.close();
        self.login(&self.username.clone(), None)
    }

    /// Wait before re-probing a held name: 2 s, 4 s, then 8 s capped.
    /// Pure so the growth is unit-testable without a live server.
    fn relogin_backoff(attempt: u32) -> Duration {
        Duration::from_secs(2 << attempt.min(2))
    }

    fn drain_startup(&mut self) -> Result<()> {
        for _ in 0..500 {
            for frame in self.pump(1)? {
                if frame.name == "REBUILD_NORMAL" {
                    let _ = frame;
                }
                if self.world.ticks > 0 {
                    return Ok(());
                }
            }
        }
        Ok(())
    }

    /// Record one finished market pause: work-tick accounting for the
    /// engagement budget. Session gate only.
    pub fn note_pause(&mut self, ticks: u64) {
        self.pause_ticks = self.pause_ticks.saturating_add(ticks);
        self.pause_since = None;
        self.pauses_done = self.pauses_done.saturating_add(1);
    }

    /// Run `body` with the pause gate held: no market pause starts inside
    /// it (a sail's `p_delay` refuses every walk, live 2026-11-21). The
    /// previous hold is restored after, whatever `body` returned.
    pub fn with_pause_held<T>(&mut self, body: impl FnOnce(&mut Self) -> T) -> T {
        let held_before = self.pause_held;
        self.pause_held = true;
        let outcome = body(self);
        self.pause_held = held_before;
        outcome
    }

    /// Open one market pause at the current tick (session gate only);
    /// `note_pause` closes it.
    pub fn begin_pause(&mut self) {
        self.pause_since = Some(self.world.ticks);
    }

    /// Pause ticks billed so far, the pause in flight included: what the
    /// engagement budget subtracts from the wall-clock delta.
    pub fn pause_ticks_now(&self) -> u64 {
        let running = self.pause_since.map(|since| self.world.ticks.saturating_sub(since)).unwrap_or(0);
        self.pause_ticks.saturating_add(running)
    }

    /// Counts one bank open, apart when a market pause is in flight.
    pub fn note_bank_open(&mut self) {
        self.bank_opens = self.bank_opens.saturating_add(1);
        if self.pause_since.is_some() {
            self.pause_bank_opens = self.pause_bank_opens.saturating_add(1);
        }
    }

    /// Bank opens made by the running script: the session total minus the
    /// ones a market pause made (`kit::progress` counts only these).
    pub fn script_bank_opens(&self) -> u64 {
        self.bank_opens.saturating_sub(self.pause_bank_opens)
    }

    /// Server ticks minus market-pause ticks (the pause in flight
    /// included): the clock a silent-loop guard reads.
    pub fn work_ticks(&self) -> u64 {
        self.world.ticks.saturating_sub(self.pause_ticks_now())
    }

    /// Record what the bot is doing right now (dashboard state).
    pub fn intend(&mut self, intention: &str) {
        self.intent = intention.to_string();
    }

    /// Route every log line of this bot to `sink` (the session's ordered,
    /// buffered log) instead of stdout.
    pub fn set_line_sink(&mut self, sink: Option<LineSink>) {
        self.line_sink = sink;
    }

    /// One log line in the common format, stamped with the bot's own tick
    /// and zone (`logline`). Goes to the sink, else to stdout.
    pub fn emit(&self, level: crate::logline::Level, source: crate::logline::Source, text: &str) {
        crate::logline::emit_line(&self.line_sink, Some(self.world.ticks), &self.zone_label, level, source, text);
    }

    /// Owned stamp snapshot (tick, zone, position, sink) for lines emitted
    /// while the bot is borrowed mutably in the same expression.
    pub fn log_ctx(&self) -> crate::logline::LogCtx {
        crate::logline::LogCtx::new(self.world.ticks, &self.zone_label, self.position(), self.line_sink.clone())
    }

    /// One-line action trace (session log): every game action the bot
    /// sends. Read-only for planning: never call this from a planning view.
    pub fn act(&self, text: String) {
        self.emit(crate::logline::Level::Info, crate::logline::Source::Act, &text);
    }

    /// Script log line (INFO script).
    pub fn log(&self, text: &str) {
        self.emit(crate::logline::Level::Info, crate::logline::Source::Script, text);
    }

    /// Script log line at WARN level.
    pub fn warn(&self, text: &str) {
        self.emit(crate::logline::Level::Warn, crate::logline::Source::Script, text);
    }

    /// SDK navigation line (`nav` source) at `level`.
    pub(crate) fn nav(&self, level: crate::logline::Level, text: &str) {
        self.emit(level, crate::logline::Source::Nav, text);
    }

    /// Tick + zone stamp shared by every ticked log line: `[t=<tick> <zone>]`,
    /// "?" when unknown. Single source of format for SDK-side lines.
    pub fn tag(&self) -> String {
        format!("[t={} {}]", self.world.ticks, self.zone_label)
    }

    /// Feed one pumped frame, acking rebuilds like the client: after
    /// `mapBuild` it sends `MAP_BUILD_COMPLETE` (`Client.ts:5137`), and
    /// the server streams the new region only once the ack lands.
    ///
    /// The ledgers observe on each `PLAYER_INFO`, before it is fed: the
    /// server writes a tick's frames one by one (player info, NPC info,
    /// then each inventory, then the stats), so a pump can return in the
    /// middle of a tick. Observed there, an equip swap read as the pack
    /// half then the worn half: four `unattributed` flows (live
    /// 2026-11-16, eva_dale equip:melee, Yogosun fight:melee/men). The
    /// next tick's player info closes the previous tick whole.
    /// `feed`, a decode error dropping the connection (Client-TS `T2`
    /// path: logout, never a read on a desynced world).
    fn feed_or_drop(&mut self, frame: &Frame) -> Result<()> {
        match self.feed(frame) {
            Err(Error::Protocol(detail)) => Err(self.conn.drop_desynced(&format!("{} frame: {detail}", frame.name))),
            other => other,
        }
    }

    fn feed(&mut self, frame: &Frame) -> Result<()> {
        if frame.name == "PLAYER_INFO" {
            self.observe_ledgers();
        }
        self.world.feed(&frame.name, &frame.body)?;
        if frame.name == "UNSET_MAP_FLAG" {
            self.walk_cancels = self.walk_cancels.saturating_add(1);
        }
        if frame.name == "REBUILD_NORMAL" {
            self.send_named("MAP_BUILD_COMPLETE", &[])?;
        }
        Ok(())
    }

    /// Pump `count` ticks: recv frames, feed the world, keep the session
    /// alive. Every game wait loops on this, never on wall-clock sleep.
    /// Names what the next coin changes come from (`coin_ledger::kind`)
    /// for `coin_ledger::CONTEXT_TICKS`.
    pub fn coin_context(&mut self, kind: &'static str) {
        let until = self.world.ticks + coin_ledger::CONTEXT_TICKS;
        self.coin_ledger.set_context(kind, self.world.ticks, until);
    }

    /// `coin_context` for `ticks` (a long dialogue, a walk to the NPC).
    pub fn coin_context_for(&mut self, kind: &'static str, ticks: u64) {
        let until = self.world.ticks + ticks;
        self.coin_ledger.set_context(kind, self.world.ticks, until);
    }

    /// Names what the next change of `obj` (any: `None`) moving with
    /// `sign` (0: both) comes from, for `ticks` (`item_ledger`).
    pub fn item_action(&mut self, kind: &'static str, obj: Option<u16>, sign: i8, ticks: u64) {
        let until = self.world.ticks + ticks;
        self.item_ledger.note_action(kind, obj, sign, self.world.ticks, until);
    }

    /// Feeds the ledgers what the bot carries now (bank open: transfers):
    /// coins in the pack, every object in pack plus worn, XP per stat,
    /// and the NPC hits for the run events. Runs on every server tick
    /// boundary (`feed`); a task report calls it once at its start and
    /// end snapshots so the ledger and the snapshot see the same state.
    pub fn observe_ledgers(&mut self) {
        let bank_open = (self.tables.com_id)("bank_main:inv").is_some_and(|bank| self.world.inv.contains_key(&bank));
        let tick = self.world.ticks;
        let xp: Vec<(u8, i32)> = self.world.stats.iter().map(|(stat, (_, xp))| (*stat, *xp)).collect();
        let dead = self.world.stats.get(&3).is_some_and(|(level, _)| *level == 0);
        // Same inventories as the last full pass: the carried coins and
        // the pack are what they were, so neither is rebuilt (the item
        // ledger keeps its last pack; only the tick-dependent bookkeeping
        // runs).
        if let Some((rev, carried)) = self.ledger_seen {
            if rev == self.world.inv_rev && self.item_ledger.has_pack() {
                self.coin_ledger.observe(carried, bank_open, tick);
                let hits = std::mem::take(&mut self.world.npc_hits);
                self.run_events.observe(tick, run_events::magic_xp(&xp), &hits);
                self.item_ledger.observe_same_pack(tick, bank_open, &xp, dead);
                return;
            }
        }
        let (com, slots) = self.backpack();
        if com.is_none() {
            return;
        }
        let coins = (self.tables.find_obj_by_name)("coins").unwrap_or(995);
        let carried: u32 = slots.iter().filter(|(_, (held, _))| *held == coins).map(|(_, (_, count))| *count).sum();
        self.coin_ledger.observe(carried, bank_open, tick);
        let mut pack: std::collections::HashMap<u16, u32> = std::collections::HashMap::new();
        for (_, (held, count)) in &slots {
            *pack.entry(*held).or_insert(0) += *count;
        }
        if let Some(worn) = (self.tables.com_id)("wornitems:wear").and_then(|worn| self.world.inv.get(&worn)) {
            for (held, count) in worn.values() {
                *pack.entry(*held).or_insert(0) += *count;
            }
        }
        let context = self.coin_ledger.context();
        let hits = std::mem::take(&mut self.world.npc_hits);
        self.run_events.observe(tick, run_events::magic_xp(&xp), &hits);
        self.item_ledger.observe(item_ledger::Seen { pack, bank_open, tick, xp, dead, context });
        self.ledger_seen = Some((self.world.inv_rev, carried));
    }

    pub fn pump(&mut self, count: u32) -> Result<Vec<Frame>> {
        let mut frames = Vec::new();
        for _ in 0..count {
            self.keepalive_if_due()?;
            let frame = self.conn.recv()?;
            self.feed_or_drop(&frame)?;
            frames.push(frame);
            for _ in 0..DRAIN_PER_PUMP {
                if !self.conn.available()? {
                    break;
                }
                self.keepalive_if_due()?;
                let frame = self.conn.recv()?;
                self.feed_or_drop(&frame)?;
                frames.push(frame);
            }
        }
        if let Some(hook) = self.on_pump.clone() {
            if !hook(self) {
                return Err(Error::Interrupted(format!("run stopped at {}", crate::logline::pos_lxz(self.position()))));
            }
        }
        self.note_trail();
        if let Some(gate) = self.pause_gate.clone().filter(|_| !self.pause_held) {
            if !gate(self) {
                return Err(Error::Interrupted(format!("run stopped at {}", crate::logline::pos_lxz(self.position()))));
            }
        }
        Ok(frames)
    }

    /// Read every frame the server already sent, never blocking. After
    /// a stretch without pumping (a slow plan answer: 0.2-2.7 s live,
    /// i.e. 3-45 dev ticks) the socket holds ticks that predate the next
    /// send; a tick watch started before reading them counts them as
    /// its own. Returns the ticks drained. No hooks: the next pump runs
    /// them.
    pub(crate) fn catch_up(&mut self) -> Result<u64> {
        let before = self.world.ticks;
        let mut drained = 0usize;
        while drained < CATCH_UP_CAP && self.conn.available()? {
            self.keepalive_if_due()?;
            let frame = self.conn.recv()?;
            self.feed_or_drop(&frame)?;
            drained += 1;
        }
        if drained > 0 {
            self.note_trail();
        }
        Ok(self.world.ticks.saturating_sub(before))
    }

    pub fn combat_level(&self) -> Option<u8> {
        crate::snapshot::combat_level(&self.world.stats)
    }

    /// Auto-run for every walk leg: latches on at full energy, stays on
    /// while it drains, releases at empty. Mirrors the run button (the
    /// server forces run off at 0 too); MOVE legs just carry the flag.
    pub fn want_run(&mut self) -> bool {
        if self.world.energy >= 100 {
            self.run_latch = true;
        } else if self.world.energy == 0 {
            self.run_latch = false;
        }
        self.run_latch
    }

    pub fn say(&mut self, text: &str) -> Result<()> {
        self.act(format!("say {text}"));
        let mut body = crate::buffer::Writer::new();
        body.u8(0);
        body.u8(0);
        body.raw(&crate::words::pack(text));
        self.send_named("MESSAGE_PUBLIC", &body.bytes())
    }

    /// NO_TIMEOUT keepalive (never IDLE_TIMER: the server treats that as
    /// an idle-logout request). Counts as a response, nothing more.
    pub fn idle(&mut self) -> Result<()> {
        self.send_named("NO_TIMEOUT", &[])
    }

    /// Keepalive when due by ticks or wall clock, whichever comes first.
    /// The wall leg covers intake stalls: a client that drains slower than
    /// the server still looks alive to the 100-tick silence timeout.
    fn keepalive_if_due(&mut self) -> Result<()> {
        let now = Instant::now();
        let wall_due = match self.last_keepalive {
            Some(seen) => now.duration_since(seen) >= KEEPALIVE_WALL,
            None => true,
        };
        if wall_due || self.world.ticks.saturating_sub(self.last_send_tick) >= KEEPALIVE_TICKS {
            self.idle()?;
            self.last_keepalive = Some(now);
        }
        Ok(())
    }

    fn send_named(&mut self, name: &str, payload: &[u8]) -> Result<()> {
        let outcome = self.conn.send(name, payload);
        if outcome.is_ok() {
            self.last_send_tick = self.world.ticks;
        }
        outcome
    }

    /// Unpaced send: door crossing only (travel.rs `step_door_through`).
    /// Every other caller uses the paced `send_named`.
    pub(crate) fn send_named_now(&mut self, name: &str, payload: &[u8]) -> Result<()> {
        let outcome = self.conn.send_immediate(name, payload);
        if outcome.is_ok() {
            self.last_send_tick = self.world.ticks;
        }
        outcome
    }

    /// Paint every map square touching the radius around (x, z).
    /// No pack index means no maps: nothing is painted.
    pub fn ensure_area(&mut self, x: i32, z: i32, radius: i32) {
        if let Some(pack) = self.maps.as_mut() {
            pack.ensure_area(&mut self.collision, &mut self.world.static_locs, &mut self.doors, &mut self.toll_gates, x, z, radius);
        }
    }

    /// Paint the full index (explicit full-map tools only).
    pub fn ensure_all(&mut self) {
        if let Some(pack) = self.maps.as_mut() {
            pack.ensure_all(&mut self.collision, &mut self.world.static_locs, &mut self.doors, &mut self.toll_gates);
        }
    }

    /// Copy of the live state for read-only serving off the pump path.
    pub fn snapshot(&self) -> Snapshot {
        // Tells cap with the heartbeat (matches the 25 chat lines): the
        // live log is unbounded, the snapshot is per-second traffic.
        let mut private: Vec<crate::world::ChatLine> = self.world.private.iter().rev().take(25).cloned().collect();
        private.reverse();
        Snapshot {
            position: self.world.position(),
            ticks: self.world.ticks,
            modal: self.world.modal.clone(),
            stats: self.world.stats.clone(),
            inv: self.world.inv.clone(),
            inv_cap: self.world.inv_cap.clone(),
            backpack_com: (self.tables.com_id)("inventory:inv"),
            texts: self.world.texts.clone(),
            private,
            energy: self.world.energy,
            intent: self.intent.clone(),
        }
    }

    /// Best-effort logout trigger, then the socket shuts anyway. A missed
    /// trigger only costs a server-side idle timeout: the next login
    /// retries through "already logged in".
    pub fn close(&mut self) {
        if let Some(com) = (self.tables.com_id)("logout:try_logout") {
            let mut body = crate::buffer::Writer::new();
            body.u16(com);
            let _ = self.send_named("IF_BUTTON", &body.bytes());
        }
        self.conn.close();
        self.intent = "closed".to_string();
    }
}

/// Aggregate carried items: {obj_id: count} across open inventories.
pub fn aggregate(inv: &HashMap<u16, HashMap<u8, (u16, u32)>>) -> HashMap<u16, u32> {
    crate::snapshot::aggregate(inv)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Micro-benchmark (`--ignored --nocapture`): `observe_ledgers` per
    /// player-info frame with a 28-slot pack, 12 worn, 25 stats and no
    /// change; `ledger_seen` cleared each time is the former behaviour.
    #[test]
    #[ignore]
    fn bench_observe_ledgers_unchanged() {
        let mut bot = Bot::new("127.0.0.1", 43594, ".", ".");
        bot.tables.com_id = |name| match name {
            "inventory:inv" => Some(3214),
            "bank_main:inv" => Some(5382),
            "wornitems:wear" => Some(3213),
            _ => None,
        };
        bot.tables.find_obj_by_name = |name| if name == "coins" { Some(995) } else { None };
        bot.world.inv.insert(3214, (0..28u8).map(|slot| (slot, (995 + u16::from(slot), 3u32))).collect());
        bot.world.inv.insert(3213, (0..12u8).map(|slot| (slot, (2000 + u16::from(slot), 1u32))).collect());
        for stat in 0..25u8 {
            bot.world.stats.insert(stat, (50, 100_000));
        }
        bot.world.touch_inv();
        let frames = 50_000;
        let started = std::time::Instant::now();
        for _ in 0..frames {
            bot.ledger_seen = None;
            bot.observe_ledgers();
        }
        let before = started.elapsed().as_nanos() as f64 / frames as f64;
        let started = std::time::Instant::now();
        for _ in 0..frames {
            bot.observe_ledgers();
        }
        let after = started.elapsed().as_nanos() as f64 / frames as f64;
        eprintln!("BENCH observe_ledgers: {before:.0} ns/frame full pass, {after:.0} ns/frame unchanged shortcut");
    }

    /// Lot 6.2: `observe_ledgers` skipping the pack rebuild while the
    /// inventories keep their revision leaves the ledgers exactly as a
    /// full pass each time (`ledger_seen` cleared before every call is the
    /// former behaviour).
    #[test]
    fn ledgers_are_identical_with_and_without_the_unchanged_shortcut() {
        fn bot() -> Bot {
            let mut bot = Bot::new("127.0.0.1", 43594, ".", ".");
            bot.tables.com_id = |name| match name {
                "inventory:inv" => Some(3214),
                "bank_main:inv" => Some(5382),
                "wornitems:wear" => Some(3213),
                _ => None,
            };
            bot.tables.find_obj_by_name = |name| if name == "coins" { Some(995) } else { None };
            bot
        }
        let (mut fast, mut full) = (bot(), bot());
        let pack = |items: &[(u8, u16, u32)]| -> HashMap<u8, (u16, u32)> { items.iter().map(|(slot, obj, n)| (*slot, (*obj, *n))).collect() };
        for step in 0..40u64 {
            for bot in [&mut fast, &mut full] {
                bot.world.ticks = 100 + step;
                match step {
                    3 => bot.world.inv.insert(3214, pack(&[(0, 995, 10), (1, 1511, 4)])).map(|_| ()).unwrap_or(()),
                    7 => bot.world.inv.insert(3214, pack(&[(0, 995, 25), (1, 1511, 4)])).map(|_| ()).unwrap_or(()),
                    12 => bot.world.inv.insert(5382, pack(&[(0, 995, 1000)])).map(|_| ()).unwrap_or(()),
                    14 => bot.world.inv.insert(3214, pack(&[(0, 995, 5)])).map(|_| ()).unwrap_or(()),
                    16 => bot.world.inv.insert(3213, pack(&[(3, 1205, 1)])).map(|_| ()).unwrap_or(()),
                    18 => {
                        bot.world.inv.remove(&5382);
                    }
                    25 => bot.world.inv.insert(3214, pack(&[])).map(|_| ()).unwrap_or(()),
                    _ => {}
                }
                if matches!(step, 3 | 7 | 12 | 14 | 16 | 18 | 25) {
                    bot.world.touch_inv();
                }
                if step == 9 || step == 30 {
                    bot.world.stats.insert(0, (10, 1500 + step as i32));
                }
                if step == 11 {
                    bot.coin_context(item_ledger::kind::DROPPED);
                }
            }
            fast.observe_ledgers();
            full.ledger_seen = None;
            full.observe_ledgers();
            assert_eq!(fast.coin_ledger.flows, full.coin_ledger.flows, "coin flows at step {step}");
            assert_eq!(fast.item_ledger.flows, full.item_ledger.flows, "item flows at step {step}");
            assert_eq!(fast.run_events, full.run_events, "run events at step {step}");
            assert_eq!(fast.item_ledger.skills_at(100 + step), full.item_ledger.skills_at(100 + step), "skills at step {step}");
        }
        assert!(!fast.item_ledger.flows.is_empty(), "the scenario records flows");
        assert!(fast.ledger_seen.is_some());
    }

    /// The market pause in flight counts as pause from its first tick;
    /// `note_pause` closes it into the billed total.
    #[test]
    fn pause_in_flight_is_billed_as_pause() {
        let mut bot = Bot::new("127.0.0.1", 43594, ".", ".");
        bot.world.ticks = 1000;
        bot.note_pause(40);
        assert_eq!(bot.pause_ticks_now(), 40, "closed pauses only");
        bot.begin_pause();
        bot.world.ticks = 1700;
        assert_eq!(bot.pause_ticks_now(), 740, "the running pause counts too");
        bot.note_pause(700);
        assert_eq!(bot.pause_since, None, "closed");
        bot.world.ticks = 1800;
        assert_eq!(bot.pause_ticks_now(), 740, "no double count once closed");
    }

    /// Live 2026-11-22: bank opens of the market delivery were billed to the
    /// script as bank churn. Opens and ticks of a pause are not the script's.
    #[test]
    fn pause_bank_opens_and_ticks_are_not_the_scripts() {
        let mut bot = Bot::new("127.0.0.1", 43594, ".", ".");
        bot.world.ticks = 100;
        bot.note_bank_open();
        bot.note_bank_open();
        bot.begin_pause();
        bot.world.ticks = 700;
        bot.note_bank_open();
        bot.note_bank_open();
        assert_eq!(bot.work_ticks(), 100, "a running pause is not work");
        bot.note_pause(600);
        bot.note_bank_open();
        assert_eq!(bot.bank_opens, 5);
        assert_eq!(bot.script_bank_opens(), 3, "2 before + 1 after, the 2 of the pause excluded");
        assert_eq!(bot.work_ticks(), 100);
    }

    #[test]
    fn lines_go_to_the_sink_in_the_common_format() {
        use std::sync::{Arc, Mutex};
        let mut bot = Bot::new("127.0.0.1", 43594, ".", ".");
        bot.world.ticks = 447;
        bot.zone_label = "Lumbridge".to_string();
        let seen = Arc::new(Mutex::new(Vec::<String>::new()));
        let sink_seen = Arc::clone(&seen);
        bot.set_line_sink(Some(Arc::new(move |line: &str| sink_seen.lock().unwrap().push(line.to_string()))));
        bot.log("hello");
        bot.warn("careful");
        bot.act("close_modal".to_string());
        bot.nav(crate::logline::Level::Warn, "seg 1/2 -> FAIL x");
        let lines = seen.lock().unwrap().clone();
        let rest: Vec<&str> = lines.iter().map(|line| line.split_once("] ").unwrap().1).collect();
        assert_eq!(
            rest,
            ["[t=447 Lumbridge] INFO script hello", "[t=447 Lumbridge] WARN script careful", "[t=447 Lumbridge] INFO act close_modal", "[t=447 Lumbridge] WARN nav seg 1/2 -> FAIL x"]
        );
        assert!(lines[0].starts_with('[') && lines[0].as_bytes()[9] == b']');
    }

    #[test]
    fn tag_stamps_tick_and_zone() {
        let mut bot = Bot::new("127.0.0.1", 43594, ".", ".");
        assert_eq!(bot.tag(), "[t=0 ?]");
        bot.world.ticks = 447;
        bot.zone_label = "Lumbridge".to_string();
        assert_eq!(bot.tag(), "[t=447 Lumbridge]");
    }

    /// Auto-run latches at full, holds while draining, releases at
    /// empty, stays off through the regen climb: no flap, one place
    /// (every walk leg reads `want_run`).
    #[test]
    fn run_latch_holds_until_empty() {
        let mut bot = Bot::new("127.0.0.1", 43594, ".", ".");
        bot.world.energy = 100;
        assert!(bot.want_run(), "full energy latches run on");
        assert!(bot.want_run(), "already on stays on, no re-toggle");
        bot.world.energy = 93;
        assert!(bot.want_run(), "draining holds the latch");
        bot.world.energy = 1;
        assert!(bot.want_run(), "near-empty still holds");
        bot.world.energy = 0;
        assert!(!bot.want_run(), "empty releases the latch");
        bot.world.energy = 50;
        assert!(!bot.want_run(), "regen climb stays off until full");
        bot.world.energy = 100;
        assert!(bot.want_run(), "full latches back on");
    }

    /// Received tells are observable off the pump path: a fed
    /// `MESSAGE_PRIVATE` lands in the snapshot the calls serve.
    #[test]
    fn received_tells_reach_the_snapshot() {
        use crate::words::{pack, to_base37, unpack};
        let mut bot = Bot::new("127.0.0.1", 43594, ".", ".");
        let mut body = to_base37("t02").to_be_bytes().to_vec();
        body.extend([0, 0, 0, 0, 0]);
        body.extend(pack("meet at varrock"));
        bot.world.feed("MESSAGE_PRIVATE", &body).expect("tell feeds");
        assert_eq!(bot.world.private.len(), 1, "live log records the tell");
        let snap = bot.snapshot();
        assert_eq!(snap.private.len(), 1, "snapshot carries the tell");
        assert_eq!(snap.private[0].who, "t02");
        // Wire packing capitalizes and pads: the snapshot carries the
        // decoded text, whatever the packing normalized.
        assert_eq!(snap.private[0].text, unpack(&pack("meet at varrock")));
    }

    /// Held-name probe backs off (2 s, 4 s, 8 s capped) instead of
    /// hammering at a fixed period.
    #[test]
    fn relogin_backoff_grows_then_caps() {
        let waits: Vec<u64> = (0..8).map(|attempt| Bot::relogin_backoff(attempt).as_secs()).collect();
        assert_eq!(waits, vec![2, 4, 8, 8, 8, 8, 8, 8]);
    }

    /// A fed rebuild updates the zone first, then attempts the ack: the
    /// dead socket fails at `Login`, proving the send was reached (the
    /// client sends `MAP_BUILD_COMPLETE` after every rebuild). A plain
    /// frame feeds clean offline, proving only rebuilds ack.
    #[test]
    fn rebuild_feeds_state_then_acks_like_the_client() {
        let mut bot = Bot::new("127.0.0.1", 43594, ".", ".");
        let rebuild = Frame { opcode: 231, name: "REBUILD_NORMAL".to_string(), body: vec![0, 50, 0, 50] };
        let err = bot.feed(&rebuild).expect_err("ack send needs a socket");
        assert!(format!("{err}").contains("not logged in"), "ack attempted after feed, got: {err}");
        assert_eq!((bot.world.base_x, bot.world.base_z), ((50 - 6) << 3, (50 - 6) << 3), "feed ran before the ack");
        let plain = Frame { opcode: 171, name: "IF_CLOSE".to_string(), body: vec![] };
        assert!(bot.feed(&plain).is_ok(), "non-rebuild sends nothing");
    }

    /// Live 2026-11-16 (eva_dale equip:melee t=1719, Yogosun
    /// fight:melee/men t=1986): one wield gave four `unattributed` flows
    /// (battleaxe -1 +1, longsword -1 +1). The server writes the pack and
    /// the worn inventories as two frames of the same tick; a ledger
    /// observed after a pump that stopped between them saw two halves.
    /// Observed on tick boundaries, the swap nets out and a real gain of
    /// the same tick still lands.
    #[test]
    fn ledgers_observe_whole_server_ticks() {
        const PACK: u16 = 3214;
        const WORN: u16 = 1688;
        fn coms(name: &str) -> Option<u16> {
            match name {
                "inventory:inv" => Some(PACK),
                "wornitems:wear" => Some(WORN),
                _ => None,
            }
        }
        fn slot_frame(com: u16, slot: u8, obj: u16, count: u8) -> Frame {
            let mut body = com.to_be_bytes().to_vec();
            body.push(slot);
            body.extend((obj + 1).to_be_bytes());
            body.push(count);
            Frame { opcode: 0, name: "UPDATE_INV_PARTIAL".to_string(), body }
        }
        let tick = Frame { opcode: 0, name: "PLAYER_INFO".to_string(), body: vec![0, 0] };
        let (longsword, battleaxe, bones) = (1301u16, 1371u16, 526u16);
        let mut bot = Bot::new("127.0.0.1", 43594, ".", ".");
        bot.tables.com_id = coms;
        bot.feed(&slot_frame(PACK, 0, longsword, 1)).expect("pack");
        bot.feed(&slot_frame(WORN, 3, battleaxe, 1)).expect("worn");
        bot.feed(&tick).expect("tick 1");
        bot.feed(&tick).expect("tick 2: baseline observed");
        // One tick: wield the longsword (pack half, then worn half), and
        // pick up bones.
        bot.feed(&slot_frame(PACK, 0, battleaxe, 1)).expect("pack half");
        bot.feed(&slot_frame(WORN, 3, longsword, 1)).expect("worn half");
        bot.feed(&slot_frame(PACK, 1, bones, 1)).expect("bones");
        bot.feed(&tick).expect("tick 3");
        let flows: Vec<(u16, i64)> = bot.item_ledger.flows.iter().map(|flow| (flow.obj, flow.delta)).collect();
        assert_eq!(flows, vec![(bones, 1)], "the swap moves nothing out, the gain lands");
    }

    /// The ack resolves its op name (a bad name fails `Protocol`, never
    /// reaches the socket): dead socket reads `Login`, proving the send
    /// path is wired for the empty payload.
    #[test]
    fn map_build_complete_reaches_the_send_path() {
        let mut bot = Bot::new("127.0.0.1", 43594, ".", ".");
        let outcome = bot.send_named("MAP_BUILD_COMPLETE", &[]);
        assert!(matches!(outcome, Err(Error::Login(_))), "dead socket fails at login, never at the op name: {outcome:?}");
    }
}

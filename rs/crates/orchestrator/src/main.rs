#![forbid(unsafe_code)]
//! Orchestrator binary: CLI client plus daemon socket serving.
//! Daemon supervision lives in daemon.rs, the CLI in cli.rs.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::sync::Arc;
use std::time::Duration;

use lifescape_json::{self as json, Value, object, str_value};
use lifescape_orchestrator::{paths, web};
use lifescape_orchestrator::cli::cli;
use lifescape_orchestrator::daemon::Orchestrator;

fn serve_client(orch: &Arc<Orchestrator>, stream: UnixStream) {
    lifescape_orchestrator::res_stats::record_connection();
    let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
    let mut line = String::new();
    if BufReader::new(&stream).read_line(&mut line).is_err() {
        return;
    }
    let request = if line.trim().is_empty() {
        object(vec![])
    } else {
        json::parse(&line).unwrap_or_else(|error| {
            object(vec![("ok", Value::Bool(false)), ("error", str_value(&error.to_string()))])
        })
    };
    lifescape_orchestrator::cpu_profile::label_request(&request_kind(&request));
    let start = std::time::Instant::now();
    let reply = if request.as_obj().is_some() && request.get("ok").is_null() {
        match request.get("type").as_str() {
            // Worker push frames (snapshots/events): no CLI round-trip.
            Some("snapshot") | Some("event") => orch.ingest_push(&request),
            _ => dispatch_open(orch, &request),
        }
    } else {
        // A parse error already carries ok:false; never dispatch it.
        request
    };
    if start.elapsed() > std::time::Duration::from_secs(2) {
        lifescape_orchestrator::logln!("daemon: slow dispatch {:?}s", start.elapsed());
    }
    let mut buf = json::stringify(&reply);
    buf.push('\n');
    let _ = (&stream).write_all(buf.as_bytes());
}

/// CPU-profile label: `push:<type>` for one-shot worker pushes,
/// `cmd:market:<op>` for market ops over the CLI socket, `cmd:<cmd>`.
fn request_kind(request: &Value) -> String {
    match (request.get("type").as_str(), request.get("cmd").as_str()) {
        (Some(kind @ ("snapshot" | "event")), _) => format!("push:{kind}"),
        (_, Some("market")) => format!("cmd:market:{}", request.get("op").as_str().unwrap_or("?")),
        (_, Some(command)) => format!("cmd:{command}"),
        _ => "cmd:?".to_string(),
    }
}

// "open"/"redeploy" spawn supervisors, so they need the Arc; every other command
// runs on &Orchestrator.
fn dispatch_open(orch: &Arc<Orchestrator>, request: &Value) -> Value {
    let account = request.get("account").as_str().unwrap_or("").to_string();
    match request.get("cmd").as_str() {
        Some("open") => return orch.open_job(&account, false),
        Some("redeploy") => return orch.redeploy_job(&account),
        _ => {}
    }
    orch.dispatch(request)
}

fn daemon_main() -> i32 {
    // The configuration, read once: printed, then handed down to what it
    // configures (lot 5.10).
    let config = lifescape_orchestrator::config::Config::from_env();
    lifescape_orchestrator::rates_service::install_snapshot_path(config.rates_path.clone());
    lifescape_orch_brain::brain_redraw_gate::install(config.redraw_gate);
    let orch = Arc::new(Orchestrator::with_config(config.clone()));
    if paths::socket_path().exists() {
        match UnixStream::connect(paths::socket_path()) {
            Ok(_) => {
                eprintln!("daemon already running, refusing to start");
                return 1;
            }
            Err(_) => {
                let _ = std::fs::remove_file(paths::socket_path());
            }
        }
    }
    let server = match UnixListener::bind(paths::socket_path()) {
        Ok(server) => server,
        Err(error) => {
            eprintln!("bind failed: {error}");
            return 1;
        }
    };
    if std::fs::write(paths::pid_path(), std::process::id().to_string()).is_err() {
        eprintln!("pid write failed");
        return 1;
    }
    for line in lifescape_orchestrator::startup_config::lines(&config) {
        lifescape_orchestrator::logln!("{line}");
    }
    // Downtime clock before any brain pass: the stop is not a wait.
    lifescape_orchestrator::brain_downtime::start();
    let dispatch: web::Dispatch = {
        let inner = orch.clone();
        Arc::new(move |request: Value| dispatch_open(&inner, &request))
    };
    let port = config.web_port;
    // Precomputed spectator map (SKIP when the pack hash is unchanged):
    // failures never block the daemon, the client shows fallback text.
    match lifescape_orchestrator::mapbuild::ensure_static_map(&lifescape_orchestrator::paths::static_dir()) {
        Ok(report) => println!("{report}"),
        Err(error) => eprintln!("static map unavailable: {error}"),
    }
    web::start_web(dispatch, port);
    // One `cpu-profile threads` line a minute: every daemon thread group.
    lifescape_orchestrator::thread_profile::start();
    // Pathfinding service: one snapshot for every worker. Any load
    // error leaves it down (every plan then fails `nav-down`, never a
    // local plan); the daemon itself never depends on it.
    let _plan_service = match lifescape_orchestrator::plan_service::load_snapshot() {
        Ok(snapshot) => match lifescape_orchestrator::plan_service::start(snapshot) {
            Ok(service) => {
                println!("pathfinding service on {}", lifescape_orchestrator::plan_service::socket_path().display());
                lifescape_orchestrator::nav_profile::start(service.clone());
                Some(service)
            }
            Err(error) => {
                eprintln!("pathfinding service unavailable ({error}); workers fail nav-down");
                None
            }
        },
        Err(error) => {
            eprintln!("pathfinding service unavailable ({error}); workers fail nav-down");
            None
        }
    };
    lifescape_orchestrator::holdings::start_sampler(orch.clone());
    // Hiscores: snapshot at most every 30 min, first one 240 s after
    // the start (after the restore spike); the page serves the cache.
    lifescape_orchestrator::hiscores_service::start(orch.clone());
    // XP page: same 30-minute snapshot mechanism, read from the store.
    lifescape_orchestrator::xp_service::start(orch.clone());
    // Guides: one set of every view built every 300 s by the `guides`
    // thread; the API and the brain read the last one, never build.
    lifescape_orchestrator::guides_store::start(orch.clone());
    // Errors page: one collector thread feeds `error_events` (pushed
    // task errors, brain log lines, rescanned dossiers and deals).
    lifescape_orchestrator::errors_ingest::start(&orch);
    // Disconnected bots left idle are reopened after a grace delay.
    lifescape_orchestrator::daemon_reopen::start(&orch);
    // Retention: failure dossiers past 7 days, cancelled orders past 14 days.
    lifescape_orchestrator::retention::start();
    // Market: catalogue from the dumps, store opened here alone, demo
    // history seeded when empty, socket beside the session sockets.
    match lifescape_orchestrator::market_service::start() {
        Ok(service) => {
            let probe = lifescape_json::object(vec![("op", lifescape_json::str_value("stats"))]);
            println!(
                "market on {} ({} items)",
                lifescape_orchestrator::market_service::socket_path().display(),
                service.handle(&probe).get("items").as_i64().unwrap_or(-1)
            )
        }
        Err(error) => eprintln!("market service unavailable ({error}); market page shows the error"),
    };
    // Handover convocations: sweeps, staggered poses, one delivery per bot.
    // After the market registry exists (the loop exits when it does not).
    lifescape_orchestrator::market_convene::start_convene_loop(orch.clone());
    // E2 persistent pushes: one stream per worker, one reader thread
    // daemon-side (`push.sock`). The CLI socket below keeps its 1
    // req/1 reply shape on a bounded pool (no thread per message).
    {
        let inner = orch.clone();
        let dispatch: Arc<dyn Fn(Value, u64) + Send + Sync> =
            Arc::new(move |frame: Value, bytes: u64| {
                let _ = inner.ingest_push_and_wake(frame, bytes);
            });
        if let Err(error) = lifescape_orchestrator::push_hub::start_push_hub(dispatch) {
            eprintln!("push hub unavailable ({error}); workers fall back to one-shot pushes");
        }
    }
    // Worker re-adoption runs beside the services, never before them: the
    // restored workers push their state and plan routes at once, so the
    // push hub, the pathfinding service and the market must already
    // listen, and the CLI socket must answer while it runs. Serial
    // adoption first (2026-11-13: ~3–4 min with nothing listening) froze
    // every worker's pump on blocked pushes, cost server disconnects,
    // `nav-down` and `market unreachable` on each restart.
    {
        let restoring = orch.clone();
        std::thread::Builder::new()
            .name("restore-jobs".to_string())
            .spawn(move || {
                let started = std::time::Instant::now();
                restoring.restore_jobs();
                println!("restore_jobs done in {:.1}s", started.elapsed().as_secs_f64());
                // D1 (user 2026-11-17): each deploy re-tests the
                // quarantined methods on admin, a working check lifts them.
                lifescape_orchestrator::quarantine_retest::start();
            })
            .expect("restore thread spawns");
    }
    // Compressed log rotation (session logs rotate in their sink; the
    // daemon log is checked every minute; legacy `.1` files are gzipped).
    lifescape_orchestrator::log_rotate::start(paths::logs_dir(), paths::daemon_log());
    println!("orchestrator listening on {}", paths::socket_path().display());
    {
        let serve: Arc<dyn Fn(UnixStream) + Send + Sync> = {
            let inner = orch.clone();
            Arc::new(move |stream: UnixStream| serve_client(&inner, stream))
        };
        let keep_running: Arc<dyn Fn() -> bool + Send + Sync> = {
            let inner = orch.clone();
            Arc::new(move || inner.running.load(std::sync::atomic::Ordering::SeqCst))
        };
        lifescape_orchestrator::daemon_pool::serve_pooled(server, serve, keep_running);
    }
    // Graceful exit (`shutdown`): the debounced rates snapshot is written
    // before the process ends (a SIGTERM cannot be caught std-only: that
    // path loses at most one `FLUSH_PERIOD` of ingests, see `rates_flush`).
    lifescape_orchestrator::rates_flush::flush_now();
    // Navigation caches for the next start (lot N4): routes, pocket
    // verdicts, painted squares; ignored there if the data changed.
    lifescape_orchestrator::plan_service::save_state();
    let _ = std::fs::remove_file(paths::socket_path());
    let _ = std::fs::remove_file(lifescape_orchestrator::plan_service::socket_path());
    let _ = std::fs::remove_file(lifescape_orchestrator::market_service::socket_path());
    0
}

fn main() -> std::process::ExitCode {
    // First thing, before any thread starts: `logln!` reaches the errors
    // collector and the idle reasons only through this registration.
    lifescape_orchestrator::errors_ingest::register_log_sink();
    lifescape_orchestrator::log_sink::assert_registered();
    lifescape_orchestrator::market_maker::register_account_facts();
    assert!(lifescape_orchestrator::market_facts::is_registered(), "market facts not registered");
    // The brain is what the daemon and the web server call through the
    // `Autopilot` trait (layering step C): registered before any thread.
    lifescape_orch_brain::autopilot_impl::install();
    lifescape_orchestrator::autopilot::assert_registered();
    let args: Vec<String> = std::env::args().collect();
    if args.len() > 1 && args[1] == "daemon" {
        return std::process::ExitCode::from(daemon_main() as u8);
    }
    if args.len() > 1 && args[1] == "session" {
        let account = args.get(2).cloned().unwrap_or_default();
        return std::process::ExitCode::from(lifescape_orchestrator::session::run_session(&account) as u8);
    }
    std::process::ExitCode::from(cli(&args) as u8)
}

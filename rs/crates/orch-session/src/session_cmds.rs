//! Socket commands served by a session worker: run/unload/pause/
//! hold/resume/call/close plus the status/methods dispatch. Split from
//! `session` (file-size rule); state and the socket loop stay there.

#![forbid(unsafe_code)]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use lifescape_json::{self as json, Value, object, str_value};

use crate::worker_command::WorkerCommand;

use lifescape_sdk::logline::{Level, Source};
use crate::session::{now_secs, reconnect_flow, spawn_script_thread, write_heartbeat, QueuedCall, Shared};
use crate::session_calls::{execute_write, method_lists, read_from_snapshot};

/// A queued SDK call waits at most this long (in ticks) for a safe-point.
const SAFE_POINT_TICKS: u64 = 500;
/// An unload waits this long (in ticks) for the script thread to notice.
const UNLOAD_TICKS: u64 = 250;
/// Process guard when ticks are frozen (offline/CPU spin), in seconds.
const WALL_BACKSTOP: f64 = 30.0;

fn current_ticks(shared: &Shared) -> u64 {
    shared.bot.try_lock().map(|bot| bot.world.ticks).unwrap_or_else(|_| shared.inner.lock().unwrap().last_heartbeat_tick)
}

fn cmd_run(shared: &Arc<Shared>, script: &str, args: &[Value]) -> Value {
    let known: Vec<&str> = lifescape_scripts::names();
    {
        let inner = shared.inner.lock().unwrap();
        if matches!(inner.status.as_str(), "busy" | "reconnecting" | "disconnected") {
            return object(vec![("ok", Value::Bool(false)), ("error", str_value(&format!("{} is {}", shared.account, inner.status)))]);
        }
        if inner.script_alive {
            return object(vec![
                ("ok", Value::Bool(false)),
                ("error", str_value(&format!("busy: {} is running", inner.script.as_deref().unwrap_or("")))),
            ]);
        }
        if !known.iter().any(|name| *name == script) {
            return object(vec![(
                "ok",
                Value::Bool(false),
            ), (
                "error",
                str_value(&format!("unknown script {script:?} (known: {})", {
                    let mut sorted = known.clone();
                    sorted.sort_unstable();
                    sorted.join(", ")
                })),
            )]);
        }
    }
    let string_args: Vec<String> = args
        .iter()
        .map(|arg| match arg {
            Value::Str(text) => text.clone(),
            other => json::stringify(other),
        })
        .collect();
    {
        let mut inner = shared.inner.lock().unwrap();
        inner.script = Some(script.to_string());
        inner.script_args = string_args.clone();
        inner.phase = "running".to_string();
        inner.status = "running".to_string();
        inner.last_code = None;
        inner.last_error = None;
        inner.script_alive = true;
        inner.trail.clear();
    }
    shared.stop_requested.store(false, Ordering::SeqCst);
    shared.budget_stop.store(false, Ordering::SeqCst);
    shared.rescue_done.lock().unwrap().take();
    // Start carrier for the task report (contract scripts only), with a
    // fresh bank baseline: the first bank-open in-run freezes pre-stock.
    *shared.bank_baseline.lock().unwrap() = None;
    // The planner method rides `--method` (session-only, stripped before
    // the script parses its CLI, `report_meta`).
    let (script_args, method) = crate::report_meta::strip_meta(&string_args);
    // The ledgers observe on tick boundaries: close the current tick so
    // the start snapshot and the ledger position agree.
    let start = {
        let mut bot = shared.bot.lock().unwrap();
        bot.observe_ledgers();
        crate::session_report::task_start_for(&bot, script, &script_args, method.as_deref())
    };
    *shared.task_start.lock().unwrap() = start;
    spawn_script_thread(shared, script, &string_args);
    object(vec![("ok", Value::Bool(true)), ("session", shared.describe())])
}

/// Settle a finished run back to idle, never stopping a live one. The
/// daemon read `finished` off a stale snapshot while the idle drain had
/// already started a posed delivery: a plain `unload` then stopped it
/// ("run stopped", the deals reported `failed timeout`: 115289, 115532,
/// 115555, 115657, 115750 on 2026-11-22, every one a pose landing in the
/// second after a run's end). With a live script this is a no-op.
pub(crate) fn cmd_settle(shared: &Arc<Shared>) -> Value {
    if shared.inner.lock().unwrap().script_alive {
        return object(vec![("ok", Value::Bool(true)), ("session", shared.describe())]);
    }
    cmd_unload(shared)
}

fn cmd_unload(shared: &Arc<Shared>) -> Value {
    {
        let mut inner = shared.inner.lock().unwrap();
        inner.paused = false;
        if !inner.script_alive {
            inner.phase = "idle".to_string();
            inner.script = None;
            inner.script_args = Vec::new();
            if inner.status == "running" || inner.status == "finished" {
                inner.status = "idle".to_string();
            }
            drop(inner);
            shared.task_start.lock().unwrap().take();
            return object(vec![("ok", Value::Bool(true)), ("session", shared.describe())]);
        }
        inner.status = "busy".to_string();
    }
    shared.emit(Level::Info, Source::Session, &format!("=== session unload {} ===", shared.account));
    shared.stop_requested.store(true, Ordering::SeqCst);
    let start_tick = current_ticks(shared);
    let start_wall = now_secs();
    while shared.inner.lock().unwrap().script_alive {
        if current_ticks(shared).saturating_sub(start_tick) >= UNLOAD_TICKS || now_secs() - start_wall > WALL_BACKSTOP {
            break;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    if shared.inner.lock().unwrap().script_alive {
        shared.emit(Level::Warn, Source::Session, "script thread survived unload, it finishes on its own");
        return object(vec![("ok", Value::Bool(true)), ("session", shared.describe())]);
    }
    {
        let mut queued = shared.queue.lock().unwrap();
        for call in queued.drain(..) {
            *call.outcome.lock().unwrap() = Some(Err("busy: unload in progress".to_string()));
            call.done.store(true, Ordering::SeqCst);
        }
    }
    shared.stop_requested.store(false, Ordering::SeqCst);
    if shared.inner.lock().unwrap().connected {
        let pump_outcome = shared.bot.lock().unwrap().pump(1).map(|_| ());
        if pump_outcome.is_err() {
            reconnect_flow(shared);
        }
    }
    {
        let mut inner = shared.inner.lock().unwrap();
        inner.phase = "idle".to_string();
        inner.script = None;
        inner.script_args = Vec::new();
        std::env::set_var("LIFESCAPE_SCRIPT", "");
        if inner.status == "running" || inner.status == "busy" {
            inner.status = "idle".to_string();
        }
    }
    write_heartbeat(shared);
    object(vec![("ok", Value::Bool(true)), ("session", shared.describe())])
}

fn cmd_pause(shared: &Arc<Shared>) -> Value {
    {
        let mut inner = shared.inner.lock().unwrap();
        if !inner.script_alive {
            return object(vec![("ok", Value::Bool(false)), ("error", str_value(&format!("nothing to pause on {}", shared.account)))]);
        }
        if inner.paused {
            return object(vec![("ok", Value::Bool(false)), ("error", str_value(&format!("{} is already paused", shared.account)))]);
        }
        inner.paused = true;
    }
    shared.emit(Level::Info, Source::Session, &format!("=== session pause {} ===", shared.account));
    object(vec![("ok", Value::Bool(true)), ("session", shared.describe())])
}

/// Manual hold: stop the run and let the idle drain pose no rescue until
/// resumed. The session stays open for manual `call` piloting.
fn cmd_hold(shared: &Arc<Shared>) -> Value {
    shared.inner.lock().unwrap().held = true;
    shared.emit(Level::Info, Source::Session, &format!("=== session hold {} ===", shared.account));
    cmd_unload(shared)
}

fn cmd_resume(shared: &Arc<Shared>) -> Value {
    {
        let mut inner = shared.inner.lock().unwrap();
        inner.held = false;
        if !inner.paused {
            return object(vec![("ok", Value::Bool(false)), ("error", str_value(&format!("{} is not paused", shared.account)))]);
        }
        inner.paused = false;
    }
    shared.emit(Level::Info, Source::Session, &format!("=== session resume {} ===", shared.account));
    object(vec![("ok", Value::Bool(true)), ("session", shared.describe())])
}

fn cmd_call(shared: &Arc<Shared>, method: &str, args: &[Value], admin: bool) -> Value {
    shared.emit(Level::Info, Source::Session, &format!("=== session call {} {method} ===", shared.account));
    let (reads, writes) = method_lists(admin);
    if reads.iter().any(|name| name == method) {
        return match shared.heartbeat.lock().unwrap().clone() {
            Some(snapshot) => match read_from_snapshot(&snapshot, method) {
                Ok(result) => object(vec![("ok", Value::Bool(true)), ("result", result)]),
                Err(error) => object(vec![("ok", Value::Bool(false)), ("error", str_value(&error))]),
            },
            None => object(vec![("ok", Value::Bool(false)), ("error", str_value("no snapshot yet"))]),
        };
    }
    if !writes.iter().any(|name| name == method) {
        if method == "cheat" && !admin {
            return object(vec![("ok", Value::Bool(false)), ("error", str_value("forbidden: cheat is staff only"))]);
        }
        return object(vec![("ok", Value::Bool(false)), ("error", str_value(&format!("unknown method {method:?}")))]);
    }
    {
        let inner = shared.inner.lock().unwrap();
        if matches!(inner.status.as_str(), "busy" | "reconnecting" | "disconnected") {
            return object(vec![("ok", Value::Bool(false)), ("error", str_value(&format!("busy: session is {}", inner.status)))]);
        }
        if shared.stop_requested.load(Ordering::SeqCst) {
            return object(vec![("ok", Value::Bool(false)), ("error", str_value("busy: unload in progress"))]);
        }
        if inner.script_alive {
            return object(vec![("ok", Value::Bool(false)), ("error", str_value("busy: script did not yield within 500 ticks"))]);
        }
    }
    let call = Arc::new(QueuedCall {
        method: method.to_string(),
        args: args.to_vec(),
        started: AtomicBool::new(false),
        done: AtomicBool::new(false),
        outcome: Mutex::new(None),
    });
    shared.queue.lock().unwrap().push_back(Arc::clone(&call));
    let start_tick = current_ticks(shared);
    let start_wall = now_secs();
    loop {
        if call.done.load(Ordering::SeqCst) {
            break;
        }
        if shared.stop_requested.load(Ordering::SeqCst) || shared.inner.lock().unwrap().closing {
            shared.queue.lock().unwrap().retain(|queued| !Arc::ptr_eq(queued, &call));
            return object(vec![("ok", Value::Bool(false)), ("error", str_value("busy: unload in progress"))]);
        }
        if current_ticks(shared).saturating_sub(start_tick) >= SAFE_POINT_TICKS || now_secs() - start_wall > WALL_BACKSTOP {
            if call.started.load(Ordering::SeqCst) {
                return object(vec![("ok", Value::Bool(false)), ("error", str_value(&format!("call {method} stalled: ticks frozen")))]);
            }
            shared.queue.lock().unwrap().retain(|queued| !Arc::ptr_eq(queued, &call));
            return object(vec![("ok", Value::Bool(false)), ("error", str_value("busy: script did not yield within 500 ticks"))]);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let outcome = call.outcome.lock().unwrap().take();
    match outcome {
        Some(Ok(result)) => object(vec![("ok", Value::Bool(true)), ("result", result)]),
        Some(Err(error)) => object(vec![("ok", Value::Bool(false)), ("error", str_value(&error))]),
        None => object(vec![("ok", Value::Bool(false)), ("error", str_value("busy: script did not yield within 500 ticks"))]),
    }
}

pub(crate) fn drain_queue(shared: &Arc<Shared>) {
    let call = shared.queue.lock().unwrap().pop_front();
    let Some(call) = call else { return };
    call.started.store(true, Ordering::SeqCst);
    let outcome = (|| {
        let mut bot = shared.bot.lock().unwrap();
        let result = execute_write(&mut bot, &call.method, &call.args)?;
        let _ = bot.pump(1);
        Ok(result)
    })();
    let _ = match outcome {
        Ok(result) => {
            *call.outcome.lock().unwrap() = Some(Ok(result));
            write_heartbeat(shared);
            Ok(())
        }
        Err(error) => {
            *call.outcome.lock().unwrap() = Some(Err(error));
            Ok::<(), ()>(())
        }
    };
    call.done.store(true, Ordering::SeqCst);
}

/// Posed market delivery: runs inline at the next safe point when a
/// script holds the bot, as its own thread when idle. One convocation at
/// a time (replaces any earlier pose), rescue keeps priority in the gate.
fn cmd_pose_market(shared: &Arc<Shared>, script: &str, args: &[Value]) -> Value {
    let known: Vec<&str> = lifescape_scripts::names();
    if !known.iter().any(|name| *name == script) {
        return object(vec![("ok", Value::Bool(false)), ("error", str_value(&format!("unknown script {script:?}")))]);
    }
    let string_args: Vec<String> = args
        .iter()
        .map(|arg| match arg {
            Value::Str(text) => text.clone(),
            other => json::stringify(other),
        })
        .collect();
    let tick = current_ticks(shared);
    // Offsets (`+N`) anchor on this login's clock at reception.
    let string_args = lifescape_scripts::market_handover::anchor_deliver_args(&string_args, tick);
    crate::session_rescue::pose_market(shared, script, &string_args, tick);
    object(vec![("ok", Value::Bool(true)), ("session", shared.describe())])
}

/// Bounded wait (wall seconds) for the bot lock before the logout: a
/// script that survived its unload still holds it.
const CLOSE_LOCK_BACKSTOP: f64 = 10.0;

/// Graceful close, acked at once (a busy worker used to blow the daemon's
/// 5 s timeout here): the stop is posted for the script's next pump, then
/// a background thread unloads (bounded), logs out and ends the serve
/// loop, so the process exits. The daemon waits that exit (bounded),
/// then terminates whatever is left.
fn cmd_close(shared: &Arc<Shared>) -> Value {
    shared.emit(Level::Info, Source::Session, &format!("=== session close {} ===", shared.account));
    shared.stop_requested.store(true, Ordering::SeqCst);
    crate::session_log::set_write_through(&shared.log_path);
    let session = shared.describe();
    let worker = Arc::clone(shared);
    let thread_name = format!("session-close-{}", worker.account);
    std::thread::Builder::new()
        .name(thread_name)
        .spawn(move || {
            let _ = cmd_unload(&worker);
            // No idle pump (hence no relogin) between the logout and the
            // end of the serve loop: unload cleared the stop flag.
            worker.stop_requested.store(true, Ordering::SeqCst);
            {
                let mut inner = worker.inner.lock().unwrap();
                inner.status = "stopped".to_string();
                inner.connected = false;
            }
            let start_wall = now_secs();
            loop {
                if let Ok(mut bot) = worker.bot.try_lock() {
                    bot.close();
                    break;
                }
                if now_secs() - start_wall > CLOSE_LOCK_BACKSTOP {
                    worker.emit(Level::Warn, Source::Session, "close: bot still busy, exiting without the logout button");
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            worker.inner.lock().unwrap().closing = true;
        })
        .expect("session close thread spawns");
    object(vec![("ok", Value::Bool(true)), ("session", session), ("closing", Value::Bool(true))])
}

/// One request, from a per-call connection or from the durable channel
/// (lot 5.9): read once into a typed command (`WorkerCommand::decode`), then
/// dispatched on the type. `set_locks` (sent by the brain, not part of the
/// daemon's operator commands) and the unknown words keep the key reading.
pub(crate) fn dispatch(shared: &Arc<Shared>, request: &Value) -> Value {
    match WorkerCommand::decode(request) {
        Some(command) => dispatch_typed(shared, command),
        None => match request.get("cmd").as_str().unwrap_or("") {
            "set_locks" => crate::session_locks::cmd_set_locks(request),
            unknown => object(vec![("ok", Value::Bool(false)), ("error", str_value(&format!("unknown command {unknown:?}")))]),
        },
    }
}

/// The worker's command loop body: one typed command, one reply.
pub(crate) fn dispatch_typed(shared: &Arc<Shared>, command: WorkerCommand) -> Value {
    match command {
        WorkerCommand::Ping => object(vec![("ok", Value::Bool(true))]),
        WorkerCommand::Status => object(vec![("ok", Value::Bool(true)), ("session", shared.describe())]),
        WorkerCommand::Methods { admin } => {
            let (reads, writes) = method_lists(admin);
            object(vec![
                ("ok", Value::Bool(true)),
                ("reads", Value::Arr(reads.into_iter().map(|name| str_value(&name)).collect())),
                ("writes", Value::Arr(writes.into_iter().map(|name| str_value(&name)).collect())),
            ])
        }
        WorkerCommand::Run { script, args } => cmd_run(shared, &script, &args),
        WorkerCommand::Unload => cmd_unload(shared),
        WorkerCommand::Settle => cmd_settle(shared),
        WorkerCommand::Pause => cmd_pause(shared),
        WorkerCommand::Hold => cmd_hold(shared),
        WorkerCommand::Resume => cmd_resume(shared),
        WorkerCommand::PoseMarket { script, args } => cmd_pose_market(shared, &script, &args.iter().map(|arg| str_value(arg)).collect::<Vec<Value>>()),
        WorkerCommand::Call { method, args, admin } => cmd_call(shared, &method, &args, admin),
        WorkerCommand::Close => cmd_close(shared),
        WorkerCommand::Note { level, text } => cmd_note(shared, &level, &text),
    }
}

/// A brain note: one `brain` line in the bot's own log (the daemon's
/// incident sink sends it; an unknown level reads as a warning).
fn cmd_note(shared: &Arc<Shared>, level: &str, text: &str) -> Value {
    let level = if level == Level::Err.as_str() { Level::Err } else { Level::Warn };
    shared.emit(level, Source::Brain, text);
    object(vec![("ok", Value::Bool(true))])
}

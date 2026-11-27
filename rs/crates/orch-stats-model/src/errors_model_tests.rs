use super::*;
use lifescape_json::{self as json, object, str_value, Value};
use lifescape_orch_core::incident::BrainIncident;

fn no_zone(_pos_x: i64, _pos_z: i64) -> String {
    String::new()
}

fn town(pos_x: i64, _pos_z: i64) -> String {
    if pos_x >= 3200 { "Varrock".to_string() } else { "Lumbridge".to_string() }
}

#[test]
fn signature_strips_numbers_coords_lists_and_chat() {
    assert_eq!(signature("failed: mine failed at (0, 3092, 3242)", "t01"), "failed: mine failed at (#,#,#)");
    assert_eq!(signature("failed: mine failed at (0,3092,3242)", "t01"), "failed: mine failed at (#,#,#)");
    assert_eq!(
        signature("travel: no route (3237,3282,0) -> (3252,3418,0): Disconnected closest=(3251,3420,0) blocked=[] blockers=[door 'loc_1530' loc=1530]", "x"),
        "travel: no route (#,#,#) -> (#,#,#): Disconnected closest=(#,#,#) blocked=[…] blockers=[…]"
    );
    assert_eq!(
        signature("step refused: leg to (3200, 3201) stalled; last game: You bury the bones.", "t01"),
        "step refused: leg to (#,#) stalled"
    );
    assert_eq!(signature("withdraw of -5 timed out (12 ticks)", "t01"), "withdraw of # timed out (# ticks)");
    assert_eq!(signature("bot fiona_park lost", "fiona_park"), "bot <acct> lost");
    assert_eq!(signature("flags=0x200   and\n more", ""), "flags=# and more");
    assert_eq!(signature("flags=0x2a0/0xc0", ""), "flags=#/#");
    // Two errors that differ only by numbers share a signature.
    assert_eq!(signature("item 1351 is not in the backpack at (0, 1, 2)", "t01"), signature("item 590 is not in the backpack at (1, 3200, 3300)", "t01"));
    let long = "x".repeat(400);
    assert!(signature(&long, "t01").chars().count() <= SIGNATURE_CAP + 1);
}

#[test]
fn clip_respects_char_boundaries() {
    assert_eq!(clip("abc", 5), "abc");
    assert_eq!(clip("ééé", 3), "é…");
}

#[test]
fn script_kind_and_node_from_args() {
    assert_eq!(script_kind("failed: x"), "Failed");
    assert_eq!(script_kind("usage: x"), "Usage");
    assert_eq!(script_kind("blocked, missing: hammer"), "Blocked");
    assert_eq!(script_kind("sdk: travel: nav-down"), "Sdk");
    let args: Vec<String> = ["cows", "--node", "n36", "--budget-max", "1"].iter().map(|arg| arg.to_string()).collect();
    assert_eq!(node_of_args(&args), "n36");
    assert_eq!(node_of_args(&[]), "");
}

#[test]
fn event_row_keeps_task_and_place() {
    let frame = object(vec![
        ("kind", str_value("script_error")),
        ("script", str_value("melee")),
        ("args", Value::Arr(vec![str_value("cows"), str_value("--node"), str_value("n36")])),
        ("message", str_value("failed: no cow near (0, 3250, 3270)")),
        ("at", Value::Arr(vec![Value::Int(0), Value::Int(3250), Value::Int(3270)])),
    ]);
    let row = from_event("t01", &frame, 1_000, &town).expect("script error row");
    assert_eq!(row.source, "task");
    assert_eq!(row.kind, "Failed");
    assert_eq!(row.node_id, "n36");
    assert_eq!(row.args, "cows --node n36");
    assert_eq!(row.position, Some((3250, 3270, 0)));
    assert_eq!(row.zone, "Varrock");
    assert_eq!(row.signature, "failed: no cow near (#,#,#)");
    let random = object(vec![("kind", str_value("random_event"))]);
    assert!(from_event("t01", &random, 1_000, &town).is_none());
}

#[test]
fn report_rows_only_for_failed_or_blocked() {
    let report = json::parse(
        r#"{"account":"t01","activity":"market","error":{"message":"run returned 1","type":"exit"},"missing":[],"node_id":"n33","stop":"failed"}"#,
    )
    .unwrap();
    let (outcome, row) = from_report("t01", &report, Some((3100, 3200, 0)), 5_000, &town).expect("failed report");
    assert_eq!(outcome.node_id, "n33");
    assert_eq!(outcome.since, 5_000 - FOLD_WINDOW_SECS);
    assert_eq!(row.kind, "exit");
    assert_eq!(row.script, "market");
    assert_eq!(row.method, "market");
    assert_eq!(row.zone, "Lumbridge");
    let blocked = json::parse(r#"{"account":"t01","activity":"smith","error":null,"missing":["hammer"],"node_id":"n15","stop":"blocked"}"#).unwrap();
    let (_, row) = from_report("t01", &blocked, None, 5_000, &no_zone).expect("blocked report");
    assert_eq!(row.kind, "Blocked");
    assert_eq!(row.message, "blocked, missing: hammer");
    assert_eq!(row.detail, "missing hammer");
    assert!(row.position.is_none());
    let done = json::parse(r#"{"account":"t01","activity":"smith","stop":"goal_reached"}"#).unwrap();
    assert!(from_report("t01", &done, None, 5_000, &no_zone).is_none());
}

/// Live 2026-11-22: 96 of 125 production blocks were runs that made
/// units and ended when the inputs ran out: a normal stock-out, no row.
/// A run that made nothing stays an error.
#[test]
fn a_productive_stock_out_is_no_error_row() {
    let made = json::parse(r#"{"account":"t01","activity":"smelt","flows":[{"cause":"input","name":"Coal","qty":-40},{"cause":"product","name":"Steel bar","qty":20}],"missing":["coal"],"node_id":"n9","stop":"blocked"}"#).unwrap();
    assert_eq!(produced_units(&made), 20);
    assert!(from_report("t01", &made, None, 5_000, &no_zone).is_none());
    let nothing = json::parse(r#"{"account":"t01","activity":"smelt","flows":[{"cause":"input","name":"Coal","qty":-4}],"missing":["coal"],"node_id":"n9","stop":"blocked"}"#).unwrap();
    assert_eq!(produced_units(&nothing), 0);
    assert!(from_report("t01", &nothing, None, 5_000, &no_zone).is_some());
    // Live 2026-11-22: smelt `locked:coal` after 15 steel bars: own
    // listing took the stock, a stock-out too.
    let locked = json::parse(r#"{"account":"t01","activity":"smelt","flows":[{"cause":"product","name":"Steel bar","qty":5}],"missing":["locked:coal"],"node_id":"n9","stop":"blocked"}"#).unwrap();
    assert!(from_report("t01", &locked, None, 5_000, &no_zone).is_none());
    let locked_nothing = json::parse(r#"{"account":"t01","activity":"smelt","missing":["locked:coal"],"node_id":"n9","stop":"blocked"}"#).unwrap();
    assert!(from_report("t01", &locked_nothing, None, 5_000, &no_zone).is_some(), "no work done: still an error");
    let level = json::parse(r#"{"account":"t01","activity":"smelt","flows":[{"cause":"product","name":"Steel bar","qty":5}],"missing":["level:smithing:40"],"node_id":"n9","stop":"blocked"}"#).unwrap();
    assert!(from_report("t01", &level, None, 5_000, &no_zone).is_some());
}

/// Live 2026-11-22: curse/magic runs that cast 28 times then ran out of
/// runes were `task/Blocked` rows (no product flow, so no stock-out).
#[test]
fn a_cast_run_that_ran_out_of_runes_is_a_stock_out() {
    let cast = json::parse(r#"{"account":"t01","activity":"curse","units":{"cast":{"curse":28}},"missing":["bodyrune"],"node_id":"n9","stop":"blocked"}"#).unwrap();
    assert_eq!(worked_units(&cast), 28);
    assert!(from_report("t01", &cast, None, 5_000, &no_zone).is_none());
    let none = json::parse(r#"{"account":"t01","activity":"curse","units":{"cast":{}},"missing":["bodyrune"],"node_id":"n9","stop":"blocked"}"#).unwrap();
    assert!(from_report("t01", &none, None, 5_000, &no_zone).is_some());
}

#[test]
fn dossier_row_has_from_dest_and_ref() {
    let dossier = json::parse(
        r#"{"account":"fiona_park","dest":{"level":0,"x":3252,"z":3418},"from":{"level":0,"x":3237,"z":3282},
            "error":{"kind":"NoRoute","expected":"route","observed":"travel: no route (3237,3282,0) -> (3252,3418,0): Disconnected"}}"#,
    )
    .unwrap();
    let row = from_dossier("fiona_park-39560.json", 7_000, &dossier, &town).expect("dossier row");
    assert_eq!(row.source, "nav");
    assert_eq!(row.kind, "NoRoute");
    assert_eq!(row.position, Some((3237, 3282, 0)));
    assert_eq!(row.detail, "dest (3252,3418,0) Varrock");
    assert_eq!(row.dossier, "fiona_park-39560.json");
    assert_eq!(row.source_ref.as_deref(), Some("nav:fiona_park-39560.json:7000"));
    assert_eq!(row.signature, "travel: no route (#,#,#) -> (#,#,#): Disconnected");
    assert!(from_dossier("x.json", 1, &object(vec![]), &town).is_none(), "no kind, no row");
}

/// Live 2026-11-13: 28 `interrupted: run stopped` nav rows in 40 min,
/// every one a budget end (`stop: budget_exhausted`) or an operator stop
/// landing mid-walk. A stop is no navigation failure: no row.
#[test]
fn interrupted_dossier_is_no_error() {
    let dossier = json::parse(
        r#"{"account":"bxkchh6x","from":{"level":0,"x":3233,"z":3409},"dest":{"level":0,"x":3222,"z":3395},
            "error":{"kind":"Interrupted","expected":"Walk tiles=41","observed":"interrupted: run stopped at (0, 3210, 3401)"}}"#,
    )
    .unwrap();
    assert!(from_dossier("bxkchh6x-16623.json", 7_000, &dossier, &town).is_none(), "a stop is not an error");
}

#[test]
fn deal_row_groups_by_reason_and_item() {
    let deal = FailedDeal {
        deal_id: 42,
        buyer: "t01".to_string(),
        seller: "t02".to_string(),
        item_id: 440,
        item_name: "Iron ore".to_string(),
        quantity: 5,
        price: 30,
        meeting: (3213, 3429, 0),
        reason: "daemon restart".to_string(),
        clock: 9_000,
    };
    let row = from_deal(&deal, &town);
    assert_eq!(row.kind, "daemon_restart");
    assert_eq!(row.signature, "deal daemon_restart: Iron ore");
    assert_eq!(row.peer, "t02");
    assert_eq!(row.zone, "Varrock");
    assert_eq!(row.source_ref.as_deref(), Some("deal:42"));
}

/// The line parser the collector used before typed incidents (kept here
/// only to prove `from_incident` rows keep today's signatures):
/// node abandons, stuck graphs and goals, skill bans, revive caps.
/// Position and zone are filled by the caller (the job's live state).
pub fn from_brain_line(line: &str, clock: i64) -> Option<ErrorRecord> {
    let rest = line.strip_prefix("brain ")?;
    let (account, rest) = rest.split_once(": ")?;
    if account.is_empty() || account.contains(' ') {
        return None;
    }
    let mut row = ErrorRecord {
        clock,
        source: "brain".to_string(),
        account: account.to_string(),
        message: clip(rest, MESSAGE_CAP),
        ..ErrorRecord::default()
    };
    if rest.starts_with("graph stuck") {
        row.kind = "graph_stuck".to_string();
        row.signature = "graph stuck, nothing left to run".to_string();
        return Some(row);
    }
    if rest.starts_with("goal stuck") {
        row.kind = "goal_stuck".to_string();
        row.signature = signature(rest, account);
        return Some(row);
    }
    // `nX no progress: …` (brain_fold: windows of a node without
    // progress toward it, the report itself was not empty).
    if let Some((node, cause)) = rest.split_once(" no progress: ").filter(|(node, _)| node.starts_with('n') && !node.contains(' ')) {
        row.kind = crate::report_progress::KIND.to_string();
        row.node_id = node.to_string();
        row.signature = format!("no progress: {}", signature(cause, account));
        return Some(row);
    }
    // `idle <N>s without a script: <reasons>` (`brain_idle`): a brain-run
    // bot idle past the alert threshold, with its last decisions.
    if let Some((_, reasons)) = rest.strip_prefix("idle ").and_then(|tail| tail.split_once(crate::log_markers::ALERT_MARKER)) {
        row.kind = "idle_bot".to_string();
        let last = reasons.rsplit(" | ").next().unwrap_or(reasons);
        row.signature = format!("idle without a script: {}", signature(last, account));
        return Some(row);
    }
    // `stranded at (x,z,level): …` (`brain_stranded`): no route leaves
    // the bot's tile, launches held, an operator decision.
    if rest.starts_with(crate::log_markers::STRANDED_MARKER) {
        row.kind = "stranded".to_string();
        row.signature = signature(rest, account);
        return Some(row);
    }
    if rest.starts_with("revive cap reached") {
        row.kind = "revive_cap".to_string();
        row.signature = signature(rest, account);
        return Some(row);
    }
    if let Some(skill_part) = rest.strip_prefix("skill ") {
        let (skill, after) = skill_part.split_once(' ')?;
        if !after.starts_with("banned") {
            return None;
        }
        row.kind = "skill_banned".to_string();
        row.script = skill.to_string();
        let cause = after.split_once(": ").map(|(_, cause)| cause).unwrap_or(after);
        row.signature = format!("skill {skill} banned: {}", signature(cause, account));
        return Some(row);
    }
    let marker = " -> abandoned (";
    let cut = rest.find(marker)?;
    let head = &rest[..cut];
    let (node, outcome) = head.split_once(' ')?;
    if !node.starts_with('n') {
        return None;
    }
    let tail = &rest[cut + marker.len()..];
    let cause = tail.split_once(") ").map(|(_, cause)| cause).unwrap_or("");
    let cause = if cause.is_empty() { outcome } else { cause };
    row.kind = "abandoned".to_string();
    row.node_id = node.to_string();
    row.signature = signature(cause, account);
    row.message = clip(cause, MESSAGE_CAP);
    Some(row)
}


fn incident_row(incident: &BrainIncident, clock: i64) -> ErrorRecord {
    from_incident(incident, clock)
}

/// Every kind of incident gives the row the daemon line gave, kind,
/// signature, node, skill and message included (existing groups keep
/// their signatures).
#[test]
fn incidents_give_the_rows_of_their_daemon_lines() {
    let incidents = vec![
        BrainIncident::abandoned("bct5rxpg", "n33", r#"Failure("exit: run returned 1")"#, "failures 3/3 blocks 0", "exit: run returned 1"),
        BrainIncident::abandoned("bct5rxpg", "n34", r#"Contract("x")"#, "failures 1/3 blocks 0", ""),
        BrainIncident::graph_stuck("will_field", "n1=Blocked: missing bronze_arrow"),
        BrainIncident::goal_stuck_next("harry_page", "defence 45"),
        BrainIncident::no_progress("harry_page", "n133", "3 budget windows in a row without progress toward the node"),
        BrainIncident::idle_bot(
            "ryan_mason",
            312,
            "n19 blocked at resolve (missing:airrune) -> pending | n20 blocked at resolve (missing:combat:43) -> pending",
        ),
        BrainIncident::stranded("t05", (3032, 3214, 1), "no route leaves this tile, launches held"),
        BrainIncident::revive_cap("t05", 3),
        BrainIncident::skill_banned("t05", "fishing", 6000, "failed", "n4", "no fishing water in range of (0, 3200, 3300) (level 1)"),
    ];
    for incident in incidents {
        let line = incident.line();
        let old = from_brain_line(&line, 10).unwrap_or_else(|| panic!("the old parser read {line}"));
        let new = incident_row(&incident, 10);
        assert_eq!(new, old, "{line}");
    }
}

/// The cause-bearing `goal <label> stuck: <cause>` line was never
/// collected (the old reader only knew `goal stuck -> next goal`); it is a
/// new, more informative group.
#[test]
fn a_goal_stuck_with_its_cause_is_a_goal_stuck_row() {
    let incident = BrainIncident::goal_stuck("harry_page", "defence 45", "mining failed at (3, 4, 5)");
    assert!(from_brain_line(&incident.line(), 1).is_none(), "the text reader skipped it");
    let row = incident_row(&incident, 1);
    assert_eq!(row.kind, "goal_stuck");
    assert_eq!(row.signature, "goal defence # stuck: mining failed at (#,#,#)");
}

#[test]
fn incident_rows_read_as_the_errors_page_expects() {
    let abandon = incident_row(&BrainIncident::abandoned("bct5rxpg", "n33", r#"Failure("exit: run returned 1")"#, "failures 3/3 blocks 0", "exit: run returned 1"), 10);
    assert_eq!((abandon.kind.as_str(), abandon.node_id.as_str(), abandon.source.as_str()), ("abandoned", "n33", "brain"));
    assert_eq!(abandon.message, "exit: run returned 1");
    assert_eq!(abandon.signature, "exit: run returned #");
    let ban = incident_row(&BrainIncident::skill_banned("t05", "fishing", 6000, "failed", "n4", "no water at (0, 3200, 3300) (level 1)"), 10);
    assert_eq!((ban.kind.as_str(), ban.script.as_str()), ("skill_banned", "fishing"));
    assert_eq!(ban.signature, "skill fishing banned: failed (node n#, no water at (#,#,#) (level #))");
    let stuck = incident_row(&BrainIncident::graph_stuck("will_field", "n1=x"), 10);
    assert_eq!((stuck.kind.as_str(), stuck.signature.as_str()), ("graph_stuck", "graph stuck, nothing left to run"));
    let idle = incident_row(&BrainIncident::idle_bot("ryan_mason", 312, "a | n20 blocked at resolve (missing:combat:43) -> pending"), 10);
    assert_eq!(idle.signature, "idle without a script: n# blocked at resolve (missing:combat:#) -> pending");
    let progress = incident_row(&BrainIncident::no_progress("harry_page", "n133", "3 windows"), 5);
    assert_eq!((progress.kind.as_str(), progress.node_id.as_str()), (crate::report_progress::KIND, "n133"));
}

#[test]
fn an_event_frame_dossier_is_kept_on_the_row() {
    let frame = json::parse(r#"{"kind":"script_error","script":"mining","message":"x","at":[0,1,2],"dossier":"run/failures/t01-9.json"}"#).unwrap();
    let row = from_event("t01", &frame, 1, &no_zone).expect("row");
    assert_eq!(row.dossier, "run/failures/t01-9.json");
    let bare = json::parse(r#"{"kind":"script_error","script":"mining","message":"x","at":[0,1,2]}"#).unwrap();
    assert_eq!(from_event("t01", &bare, 1, &no_zone).expect("row").dossier, "");
}

#[test]
fn utc_text_formats_civil_time() {
    assert_eq!(utc_text(0), "1970-01-01 00:00:00");
    assert_eq!(utc_text(1_794_565_628), "2026-11-13 10:27:08");
    assert_eq!(utc_text(951_782_400), "2000-02-29 00:00:00");
}

/// Live 2026-11-14 (pottery loops): a budget window without output is a
/// `no_progress` row (source task, pattern in the signature), the kit
/// guard's `failed: no progress …` and the brain's idle-window line are
/// grouped under the same type.
#[test]
fn silent_loops_are_no_progress_rows() {
    let report = json::parse(r#"{"activity":"pottery","node_id":"n133","stop":"budget_exhausted","ticks":6076,"items":[],"xp":[],"bank_opens":280}"#).expect("json");
    let row = from_idle_report("harry_page", &report, Some((3212, 3436, 0)), 1_000, &town).expect("flagged");
    assert_eq!((row.source.as_str(), row.kind.as_str(), row.node_id.as_str()), ("task", "no_progress", "n133"));
    assert_eq!(row.signature, "no progress no_output: pottery");
    assert_eq!(row.zone, "Varrock");
    assert!(row.detail.contains("280 bank opens"), "{}", row.detail);
    let working = json::parse(r#"{"activity":"pottery","stop":"budget_exhausted","ticks":6000,"items":[{"name":"Pie dish","qty":20}],"xp":[]}"#).expect("json");
    assert!(from_idle_report("harry_page", &working, None, 1_000, &no_zone).is_none());
    assert_eq!(script_kind("failed: no progress: pottery 3 loads in a row produced nothing"), "no_progress");
    assert_eq!(script_kind("failed: mine failed"), "Failed");
}

#[test]
fn a_contended_or_depleted_site_wait_is_no_error() {
    // D4 and the depletion rule: the brain cools the site, counts no
    // failure, no block, no ban: the state is normal and handled.
    let contended = json::parse(r#"{"account":"t01","activity":"mining","error":null,"missing":["contended:3298,3316,0"],"node_id":"n15","stop":"blocked"}"#).unwrap();
    assert!(from_report("t01", &contended, None, 5_000, &no_zone).is_none());
    let depleted = json::parse(r#"{"account":"t01","activity":"mining","error":null,"missing":["depleted:3288,3370,0,120"],"node_id":"n15","stop":"blocked"}"#).unwrap();
    assert!(from_report("t01", &depleted, None, 5_000, &no_zone).is_none());
    // A real need beside the site wait stays an error.
    let mixed = json::parse(r#"{"account":"t01","activity":"mining","error":null,"missing":["contended:3298,3316,0","iron_pickaxe"],"node_id":"n15","stop":"blocked"}"#).unwrap();
    assert!(from_report("t01", &mixed, None, 5_000, &no_zone).is_some());
    let plain = json::parse(r#"{"account":"t01","activity":"mining","error":null,"missing":["coal"],"node_id":"n15","stop":"blocked"}"#).unwrap();
    assert!(from_report("t01", &plain, None, 5_000, &no_zone).is_some());
}

/// User 2026-11-25: a run that worked and ran out of an input ends
/// `input_exhausted` (not counted as blocked); a run that made nothing, or
/// a missing lock/level/coins/site, stays `blocked`.
#[test]
fn classify_stop_splits_a_stock_out_from_a_block() {
    let stop_of = |text: &str| classify_stop(&json::parse(text).unwrap()).get("stop").as_str().unwrap().to_string();
    let made = r#"{"activity":"smelt","flows":[{"cause":"product","name":"Steel bar","qty":20}],"missing":["coal"],"stop":"blocked"}"#;
    assert_eq!(stop_of(made), INPUT_EXHAUSTED);
    let kept = classify_stop(&json::parse(made).unwrap());
    assert_eq!(kept.get("missing").as_arr().map(|rows| rows.len()), Some(1), "missing rides along for the brain");
    assert_eq!(stop_of(r#"{"activity":"curse","units":{"cast":{"curse":28}},"missing":["bodyrune"],"stop":"blocked"}"#), INPUT_EXHAUSTED);
    assert_eq!(stop_of(r#"{"activity":"smelt","flows":[{"cause":"input","name":"Coal","qty":-4}],"missing":["coal"],"stop":"blocked"}"#), "blocked");
    assert_eq!(stop_of(r#"{"activity":"smelt","flows":[{"cause":"product","name":"Steel bar","qty":5}],"missing":["level:smithing:40"],"stop":"blocked"}"#), "blocked");
    assert_eq!(stop_of(r#"{"activity":"mining","flows":[{"cause":"product","name":"Ore","qty":5}],"missing":["contended:3047,9735,0"],"stop":"blocked"}"#), "blocked");
    assert_eq!(stop_of(r#"{"activity":"smelt","flows":[{"cause":"product","name":"Steel bar","qty":5}],"stop":"goal_reached"}"#), "goal_reached");
}

fn script_error_frame(message: &str, err_kind: Option<&str>) -> Value {
    let mut fields = vec![
        ("kind", str_value("script_error")),
        ("script", str_value("melee")),
        ("message", str_value(message)),
        ("at", Value::Arr(vec![Value::Int(0), Value::Int(3250), Value::Int(3270)])),
    ];
    if let Some(kind) = err_kind {
        fields.push(("err_kind", str_value(kind)));
    }
    object(fields)
}

#[test]
fn a_typed_event_files_under_its_own_kind_per_sdk_variant() {
    for kind in [
        "Io", "Login", "Protocol", "Unreachable", "State", "Timeout", "NeverStill", "Interrupted", "Travel", "StepRefused",
        "DoorDidNotOpen", "RideDidNotMove", "RideWrongDestination", "NeedsDialogueChoice", "NoRoute", "Failed", "Usage", "Blocked", "no_progress",
    ] {
        let row = from_event("t01", &script_error_frame("whatever text", Some(kind)), 1_000, &town).expect("row");
        assert_eq!(row.kind, kind);
    }
}

#[test]
fn an_old_event_without_the_typed_fields_classifies_as_before() {
    let kind = |message: &str| from_event("t01", &script_error_frame(message, None), 1_000, &town).expect("row").kind;
    assert_eq!(kind("sdk: timeout: walk timed out"), "Sdk");
    assert_eq!(kind("failed: no cow"), "Failed");
    assert_eq!(kind("failed: no progress: 4800 logs"), crate::report_progress::KIND);
    assert_eq!(kind("usage: bad arg"), "Usage");
    assert_eq!(kind("blocked, missing: axe"), "Blocked");
    let row = from_event("t01", &script_error_frame("failed: no cow near (0, 3250, 3270)", None), 1_000, &town).expect("row");
    assert_eq!(row.signature, signature("failed: no cow near (0, 3250, 3270)", "t01"));
}

#[test]
fn a_report_uses_the_error_kind_when_present() {
    let report = |error: Vec<(&str, Value)>| {
        object(vec![("stop", str_value("failed")), ("script", str_value("walk")), ("error", object(error))])
    };
    let typed = report(vec![("type", str_value("Sdk")), ("kind", str_value("StepRefused")), ("message", str_value("step refused: x"))]);
    let (outcome, row) = from_report("t01", &typed, None, 5_000, &no_zone).expect("failed report");
    assert_eq!((row.kind.as_str(), outcome.kind.as_str()), ("StepRefused", "StepRefused"));
    let old = report(vec![("type", str_value("Sdk")), ("message", str_value("sdk: step refused: x"))]);
    let (_, row) = from_report("t01", &old, None, 5_000, &no_zone).expect("old report");
    assert_eq!(row.kind, "Sdk");
}

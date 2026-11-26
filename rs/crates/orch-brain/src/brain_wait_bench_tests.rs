//! Timing of the whole-market lot choice (what `wait_answer` pays per waiting
//! bot, CPU 2026-11-25: 450-850 ms before `planner::scan_memo`, about 100-250 ms
//! after, 278 books): `cargo test --profile release-test -p lifescape-orch-brain
//! whole_market_choice_cost -- --ignored --nocapture`.
use std::path::Path;
use std::time::Instant;

use crate::brain_bids::{choose_in, with_bot_state, MarketReader};
use crate::brain_raw_world_tests::{place, TestMarket};

#[test]
#[ignore = "bench"]
fn whole_market_choice_cost() {
    let market = TestMarket::open("mv_bench");
    let service = market.service.clone();
    let deps = &crate::brain_deps::BrainDeps::with_market(Some(service.clone()));
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/lives");
    let lives = crate::brain_launch_equiv_tests::load_dir(&dir);
    let mut pool: Vec<(String, i64)> = lifescape_gamedata::f2p::f2p_tradeable_objs()
        .iter()
        .filter_map(|obj| obj.name.map(|name| (name.to_string(), obj.obj_id as i64)))
        .filter(|(name, _)| !name.starts_with("cert_") && !lifescape_planner::obtain_legs::production_legs(name).is_empty())
        .collect();
    pool.sort();
    pool.dedup();
    eprintln!("pool {}", pool.len());
    for account in ["mv_a", "mv_b", "mv_c"] {
        let stock: Vec<(i64, i64)> = pool.iter().map(|(_, id)| (*id, 1_000)).collect();
        service.sync_holdings(account, 50_000_000, &stock);
    }
    for (index, (_, id)) in pool.iter().enumerate() {
        place(&service, "mv_a", "buy", *id, 5, 50 + (index as i64 * 37) % 3000);
        place(&service, "mv_b", "sell", *id, 5, 4000 + (index as i64 * 91) % 9000);
    }
    let live = super::tests::live_of(40);
    for life in &lives {
        let rate = crate::brain_bids::bot_rate(life);
        let t0 = Instant::now();
        let reader = MarketReader::live_answering(&life.account, deps);
        let t1 = Instant::now();
        let books = reader.value_books(&|_| None);
        let t2 = Instant::now();
        let n = books.len();
        let choice = with_bot_state(life, &live, |state| choose_in(life, &reader, rate, state, true), deps);
        let t3 = Instant::now();
        let reader2 = MarketReader::live_answering(&life.account, deps);
        let state_only = with_bot_state(life, &live, |_| 1, deps);
        let t4 = Instant::now();
        eprintln!("{}: reader {:?} value_books({n}) {:?} choose_in(whole market) {:?} bot state {:?} lot={}", life.account, t1 - t0, t2 - t1, t3 - t2, t4 - t3, choice.is_some() as u8 + state_only as u8 + reader2.value_books(&|_| None).len() as u8 * 0);
    }
}

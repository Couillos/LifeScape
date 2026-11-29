//! Flows of a chain row (user 2026-11-29, audit of the money guide: a
//! chain's profit was not backed by its flows, `superheat:iron_bar`
//! earned 332 802 an hour with flows summing to -360, and a farm feeding
//! two inputs of a chain was credited twice).
//!
//! A chain is read from its RUNS (`guide_chain::Run`): one per activity,
//! its time charged once whatever the number of inputs it feeds, its
//! whole yield valued over that time. What a run hands to a later stage
//! (a farmed ore, a farmed rune) is consumed there, neither sold nor
//! bought: it is left out of the flows, and only the SURPLUS of an
//! object (more made than the next stage needs) is sold. The row's
//! flows then list every other item of every stage, labelled with the
//! stage, plus the purchases (stage `buy`): profit = Σ flows (with the
//! folded drops) by construction.
//!
//! The market limits the volume (`supply_share`): the purchases are
//! capped by the asks and the F2P shops, the whole chain scaled to it
//! before anything is priced, so the sale walk sees the volume the chain
//! can really make.

use crate::guide_chain::{sourceable, ChainUnit};
use crate::guide_engine::{market_only_inputs, Engine, InputPricing};
use crate::guide_flows::{negligible, DropLine, OtherDrops};
use crate::guide_model::{FlowLine, Stage, WINDOW_TICKS};

/// What a chain row reads from its runs.
#[derive(Debug, Clone, Default)]
pub struct ChainFlows {
    pub lines: Vec<FlowLine>,
    pub other: OtherDrops,
    pub stages: Vec<Stage>,
    /// Objects bought per 6000 ticks of the row: (item, cause, units).
    pub buys: Vec<(String, String, f64)>,
    /// XP per 6000 ticks of the row.
    pub xp: Vec<(String, f64)>,
    pub supply_share: f64,
    /// Units of the final product per 6000 ticks of the row.
    pub units_per_6000: f64,
    /// False when a purchase or a consumed object has no price.
    pub priced: bool,
}

/// Stage label of a purchase.
pub const BUY_STAGE: &str = "buy";

struct Own {
    run: usize,
    item: String,
    cause: String,
    per_6000: f64,
}

fn add_pair(into: &mut Vec<(String, f64)>, key: &str, value: f64) {
    match into.iter_mut().find(|(name, _)| name == key) {
        Some(known) => known.1 += value,
        None => into.push((key.to_string(), value)),
    }
}

/// The flows, stages and purchases of the chain `unit` of `product` per
/// 6000 ticks of its row.
pub fn chain_flows(engine: &Engine, unit: &ChainUnit, product: &str) -> ChainFlows {
    let total_ticks: f64 = unit.runs.iter().map(|run| run.ticks).sum();
    let base = if total_ticks > 0.0 { WINDOW_TICKS / total_ticks } else { 0.0 };
    // Purchases per unit of the product, by consuming run.
    let mut buys_unit: Vec<(usize, String, String, f64)> = Vec::new();
    for (index, run) in unit.runs.iter().enumerate() {
        let per_tick = run.ticks / run.window_ticks;
        for (item, cause, qty) in run.flows.iter().filter(|(item, cause, qty)| sourceable(item, cause, *qty) && run.bought.contains(&(item.clone(), cause.clone()))) {
            buys_unit.push((index, item.clone(), cause.clone(), -qty * per_tick));
        }
    }
    let mut share: f64 = 1.0;
    let mut by_item: Vec<(&str, f64)> = Vec::new();
    for (_, item, _, units) in &buys_unit {
        match by_item.iter_mut().find(|(name, _)| name == item) {
            Some(known) => known.1 += units * base,
            None => by_item.push((item.as_str(), units * base)),
        }
    }
    for (item, units) in by_item.iter().filter(|(_, units)| *units > 0.0) {
        share = share.min(engine.supply_units(item).max(0.0) / units);
    }
    let share = share.clamp(0.0, 1.0);
    let scale = base * share;
    let mut out = ChainFlows { supply_share: share, units_per_6000: scale, priced: true, ..ChainFlows::default() };
    let mut stage_profit: Vec<f64> = vec![0.0; unit.runs.len()];
    // Own flows of every run, what it hands on removed.
    let mut own: Vec<Own> = Vec::new();
    for (index, run) in unit.runs.iter().enumerate() {
        let per_tick = run.ticks / run.window_ticks * scale;
        let mut fed: Vec<(String, f64)> = run.fed.iter().map(|(item, units)| (item.clone(), units * scale)).collect();
        for (item, cause, qty) in run.flows.iter().filter(|(item, cause, qty)| !sourceable(item, cause, *qty)) {
            let mut per_6000 = qty * per_tick;
            if per_6000 > 0.0 {
                if let Some(slot) = fed.iter_mut().find(|(name, _)| name == item) {
                    let taken = slot.1.min(per_6000);
                    slot.1 -= taken;
                    per_6000 -= taken;
                }
            }
            if per_6000.abs() > 1e-9 {
                own.push(Own { run: index, item: item.clone(), cause: cause.clone(), per_6000 });
            }
        }
        for (skill, gained) in &run.xp {
            add_pair(&mut out.xp, skill, gained * per_tick);
        }
    }
    // Rare pickups fold (`guide_flows`), the product never does.
    let mut kept: Vec<Own> = Vec::new();
    for line in own {
        if negligible(&line.item, &line.cause, line.per_6000, &|item| item == product) {
            let one = engine.sale_at(&line.item, 1.0);
            let price = one.price;
            let uncertain = engine.uncertain_price(&line.item, true, &one);
            let value = line.per_6000 * price;
            out.other.items += 1;
            out.other.units_per_6000 += line.per_6000;
            out.other.value_per_6000 += value;
            stage_profit[line.run] += value;
            match out.other.list.iter_mut().find(|drop| drop.item == line.item) {
                Some(known) => {
                    known.per_6000 += line.per_6000;
                    known.value_6000 += value;
                    known.uncertain |= uncertain;
                }
                None => out.other.list.push(DropLine { item: line.item.clone(), per_6000: line.per_6000, unit_price: price, value_6000: value, uncertain }),
            }
        } else {
            kept.push(line);
        }
    }
    out.other.list.sort_by(|left, right| right.value_6000.total_cmp(&left.value_6000));
    // Every object priced once for the volume the whole chain moves.
    let mut totals: Vec<(String, String, f64)> = Vec::new();
    for line in &kept {
        let cause = if line.per_6000 > 0.0 { String::new() } else { line.cause.clone() };
        match totals.iter_mut().find(|(item, key, _)| *item == line.item && *key == cause) {
            Some(known) => known.2 += line.per_6000,
            None => totals.push((line.item.clone(), cause, line.per_6000)),
        }
    }
    let mut lines: Vec<(usize, FlowLine)> = Vec::new();
    for line in kept {
        let cause_key = if line.per_6000 > 0.0 { String::new() } else { line.cause.clone() };
        let total = totals.iter().find(|(item, key, _)| *item == line.item && *key == cause_key).map(|found| found.2).unwrap_or(line.per_6000);
        let method = &unit.runs[line.run].method;
        let priced = engine.flow_price_on(&line.item, &line.cause, total, InputPricing::Stock, market_only_inputs(method));
        if line.per_6000 < 0.0 && line.item != "coins" && !priced.priced {
            out.priced = false;
        }
        let selling = line.per_6000 >= 0.0 || !crate::guide_engine::BOUGHT_CAUSES.contains(&line.cause.as_str());
        let uncertain = engine.uncertain_price(&line.item, selling, &priced);
        let value = line.per_6000 * priced.price;
        stage_profit[line.run] += value;
        let stage = if line.run + 1 == unit.runs.len() { String::new() } else { method.clone() };
        lines.push((line.run, FlowLine { item: line.item, cause: line.cause, per_6000: line.per_6000, unit_price: priced.price, value_6000: value, outlet: priced.outlet, traded: priced.traded, basis: priced.basis, stage, uncertain }));
    }
    // Purchases: one line per object, the whole volume walked once.
    let mut bought: Vec<(String, String, f64)> = Vec::new();
    for (_, item, cause, units) in &buys_unit {
        match bought.iter_mut().find(|(name, why, _)| name == item && why == cause) {
            Some(known) => known.2 += units * scale,
            None => bought.push((item.clone(), cause.clone(), units * scale)),
        }
    }
    let mut buy_lines: Vec<FlowLine> = Vec::new();
    for (item, cause, units) in &bought {
        let priced = engine.buy_at(item, units_of(&bought, item, *units));
        out.priced &= priced.priced;
        let uncertain = engine.uncertain_price(item, false, &priced);
        buy_lines.push(FlowLine { item: item.clone(), cause: cause.clone(), per_6000: -units, unit_price: priced.price, value_6000: -units * priced.price, outlet: priced.outlet, traded: priced.traded, basis: priced.basis, stage: BUY_STAGE.to_string(), uncertain });
        for (index, _, _, run_units) in buys_unit.iter().filter(|(_, name, why, _)| name == item && why == cause) {
            stage_profit[*index] -= run_units * scale * priced.price;
        }
    }
    lines.sort_by(|left, right| (left.0 + 1 == unit.runs.len()).cmp(&(right.0 + 1 == unit.runs.len())).reverse().then(right.1.value_6000.total_cmp(&left.1.value_6000)));
    out.lines = lines.into_iter().map(|(_, line)| line).collect();
    out.lines.extend(buy_lines);
    out.buys = bought;
    out.stages = unit.runs.iter().zip(&stage_profit).map(|(run, profit)| Stage { method: run.method.clone(), product: run.product.clone(), ticks_per_unit: run.ticks, profit_6000: *profit }).collect();
    out
}

/// Units of `item` bought under every cause (the volume its purchase
/// walks).
fn units_of(bought: &[(String, String, f64)], item: &str, own: f64) -> f64 {
    let all: f64 = bought.iter().filter(|(name, _, _)| name == item).map(|(_, _, units)| units).sum();
    if all > 0.0 {
        all
    } else {
        own
    }
}

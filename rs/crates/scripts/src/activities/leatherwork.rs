//! Leatherwork: needle and thread on tanned leather, inventory only
//! (catalogue §5.6). Hides reach the tanner NPC first (service, coins);
//! the tanner grid mapping is unverified, so tanning stays a loud dette
//! instead of a blind press. The craft answers like gem cutting.
//!
//! Process: poste tanneur (service) puis inventaire · action coudre ·
//! interface choix/compteur · intrants cuir + aiguille + fil · produits
//! pièces de cuir.

#![forbid(unsafe_code)]

use lifescape_gamedata as knowledge;
use lifescape_sdk::Bot;

use crate::kit::bank::{bank_trip, bank_withdraw_items, nearest_bank};
use crate::kit::cycle::{resolve_keep, run, StepControl};
use crate::kit::pack::{free_slots, obj_id, pack_total};
use crate::kit::press::{follow_chain, make_press, Chain};
use crate::kit::produce::{count_answer, match_option};
use crate::kit::survival::{check_events, is_death_abort, learn_level, wait_pack_streamed};
use crate::quests::common::inv_slot;
use crate::skill_walk::walk_checked_at;
use crate::{ScriptError, ScriptResult};

pub const CRAFTING_STAT: u8 = 12;
pub const NEEDLE: &str = "needle";
pub const THREAD: &str = "thread";
pub const HIDE: &str = "cow_hide";
pub const LEATHER: &str = "leather";
/// Tanning NPC family: `kit::tan` owns the grid (verified buttons).
pub use crate::kit::tan::TANNERS;
pub const DEFAULT_PRODUCT: &str = "leather_gloves";
const ITEM_TICKS: u64 = 40;

/// F2P leather recipe making `product` (members excluded).
pub fn leather_recipe(product: &str) -> Option<knowledge::recipes::Recipe> {
    knowledge::recipes::making(product, Some("leather")).into_iter().find(|entry| entry.members == Some(false))
}

/// Sew banked loads in the open session: `leatherwork [product] [count]`
/// (gloves when omitted, 0 = forever). Hides without leather tan at Ellis
/// first (verified `tanner` grid in `kit::tan`); the sew uses the verified
/// `leather_crafting` Make 10/5/1 buttons (one press covering the
/// carried leather), chat options only if they speak.
pub fn run_leatherwork(bot: &mut Bot, args: &[String]) -> ScriptResult {
    let (resource, rest) = crate::kit::cycle::split_resource(args);
    let spec = crate::kit::cycle::parse_cli("leatherwork", &rest)?;
    if spec.allow_paid {
        bot.allow_paid = true;
        bot.log("toll gates allowed for this run");
    }
    bot.allow_shop = spec.allow_shop;
    let task_keep = resolve_keep(bot, &spec)?;
    wait_pack_streamed(bot)?;
    check_events(bot)?;
    let level = learn_level(bot, CRAFTING_STAT, 1);
    let product_name = resource.as_deref().unwrap_or(DEFAULT_PRODUCT);
    // `tan:<hide>` (the planner's tanning leg) names a hide, the leather
    // in `--want` (live admin 2026-11-15: "no F2P leather recipe makes
    // cow_hide", 0 of 56 tannings in a day).
    if product_name.ends_with("_hide") {
        return crate::kit::tan::run_tanning(bot, &spec, product_name);
    }
    let recipe = leather_recipe(product_name).ok_or_else(|| ScriptError::Usage(format!("no F2P leather recipe makes {product_name:?} at {}", lifescape_sdk::logline::pos_lxz(bot.position()))))?;
    if level < recipe.level {
        return Err(crate::kit::cycle::blocked_level("crafting", i64::from(recipe.level)));
    }
    // The recipe's own material: hard leather for the hardleather body
    // (`leather.rs2`: `[opheldu,hard_leather]`), plain leather otherwise.
    // Live admin 2026-11-15: plain leather withdrawn for a hard body, the
    // tan fallback then asked for cow hides.
    let material = recipe.inputs.iter().map(|(name, _)| name.as_str()).find(|name| *name == "hard_leather" || *name == LEATHER).unwrap_or(LEATHER).to_string();
    let leather = obj_id(bot, &material)?;
    let needle = obj_id(bot, NEEDLE)?;
    let thread = obj_id(bot, THREAD)?;
    let _ = obj_id(bot, product_name)?;
    let mut bank = nearest_bank(bot)?;
    bot.log(&format!("bank at ({},{})", bank.x, bank.z));
    let mut keep_sew: Vec<u16> = vec![needle, thread, leather];
    keep_sew.extend(task_keep.iter().copied());
    bank_trip(bot, &bank, &keep_sew, 0)?;
    crate::kit::withdraw::ensure_tool(bot, &bank, needle, NEEDLE)?;
    fill_sew(bot, &bank, leather, thread)?;
    if pack_total(bot, leather) == 0 {
        // The withdraw inside names the real missing (hide or coins);
        // no `bank_items` read here: the stream is empty after close.
        tan_from_bank(bot, &bank, &keep_sew, product_name, leather, thread)?;
        if pack_total(bot, leather) == 0 {
            return Err(ScriptError::Blocked { missing: vec![material.clone()] });
        }
    }
    let outcome = run(bot, &spec, |step_bot, state| {
        check_events(step_bot)?;
        if pack_total(step_bot, leather) == 0 || pack_total(step_bot, thread) == 0 {
            bank_trip(step_bot, &bank, &keep_sew, 0)?;
            fill_sew(step_bot, &bank, leather, thread)?;
            if pack_total(step_bot, leather) == 0 {
                return Err(ScriptError::Blocked { missing: vec![material.clone()] });
            }
            if pack_total(step_bot, thread) == 0 {
                return Err(ScriptError::Blocked { missing: vec![THREAD.to_string()] });
            }
        }
        let before = pack_total(step_bot, leather);
        // The press asks only what `--want` still wants; the loop stops
        // the moment the order is met.
        while pack_total(step_bot, leather) > 0 && pack_total(step_bot, thread) > 0 && !state.want_met(step_bot, &spec) {
            match sew_batch(step_bot, &Sew { leather, needle, thread }, product_name, state.want_left(step_bot, &spec)) {
                Err(error) if is_death_abort(&error) => {
                    step_bot.warn("died sewing, restocking to retry");
                    return Ok(StepControl::Continue);
                }
                Err(error) => return Err(error),
                Ok(()) => {}
            }
        }
        let made = before.saturating_sub(pack_total(step_bot, leather));
        bank = nearest_bank(step_bot)?;
        bank_trip(step_bot, &bank, &load_end_keep(needle, thread, &task_keep), 0)?;
        Ok(state.load_done(step_bot, &format!("sewed {made} {product_name} (crafting={level})")))
    });
    outcome
}

/// Pack objects the load-end bank trip keeps: the needle (withdrawn once
/// by `ensure_tool` at the start, never by the restock), the spare
/// thread, and the task's own objects. The products go to the bank.
fn load_end_keep(needle: u16, thread: u16, task_keep: &[u16]) -> Vec<u16> {
    [needle, thread].into_iter().chain(task_keep.iter().copied()).collect()
}

/// Tan a pack of banked hides at Ellis, then come back and reload the
/// sew kit: withdraw hides + fare, walk, tan, walk back, redeposit the
/// leftovers and top up leather + thread for the loop.
fn tan_from_bank(
    bot: &mut Bot,
    bank: &lifescape_gamedata::banks::Bank,
    keep_sew: &[u16],
    product: &str,
    leather: u16,
    thread: u16,
) -> Result<(), ScriptError> {
    let Some((hide_name, _, cost, _)) = crate::kit::tan::tan_spec(product) else {
        return Err(ScriptError::Blocked { missing: vec![LEATHER.to_string()] });
    };
    let hide = obj_id(bot, hide_name)?;
    let coins = obj_id(bot, "coins")?;
    let free = free_slots(bot) as u32;
    bank_withdraw_items(bot, bank, &[hide], free.saturating_sub(1))?;
    let held = pack_total(bot, hide);
    // No stale bank-stream read: the withdraw above is the verdict. Zero
    // hides withdrawn means none banked (the old `bank_items` check after
    // `close_modal` read an empty stream and skipped the tan).
    if held == 0 {
        return Err(ScriptError::Blocked { missing: vec![hide_name.to_string()] });
    }
    bank_withdraw_items(bot, bank, &[coins], held.saturating_mul(cost))?;
    crate::kit::tan::walk_to_tanner(bot)?;
    let tanned = crate::kit::tan::tan_run(bot, product)?;
    bot.log(&format!("ok tanned {tanned} {hide_name}"));
    if !walk_checked_at(bot, bank.x as i32, bank.z as i32, bank.level as i32, crate::kit::tan::TANNER_WALK_TICKS)? {
        return Err(ScriptError::Usage(format!("no walk back to the bank at {}", lifescape_sdk::logline::pos_lxz(bot.position()))));
    }
    bank_trip(bot, bank, keep_sew, 0)?;
    fill_sew(bot, bank, leather, thread)?;
    Ok(())
}

/// Top the pack up with banked leather and thread, one thread per
/// `THREAD_USES` pieces (`leather.rs2`: a thread goes after 5 uses;
/// thread stacks), nothing when the bank holds none or the booth is far
/// (the caller reports `blocked`).
fn fill_sew(bot: &mut Bot, bank: &lifescape_gamedata::banks::Bank, leather: u16, thread: u16) -> Result<(), ScriptError> {
    let free = free_slots(bot) as u32;
    if free <= 1 || !crate::kit::withdraw::reach_bank_for(bot, bank, &[leather, thread])? {
        return Ok(());
    }
    // Thread stacks: one slot whatever the count.
    let room = if pack_total(bot, thread) == 0 { free - 1 } else { free };
    bank_withdraw_items(bot, bank, &[leather], room)?;
    let threads = threads_for(pack_total(bot, leather)).saturating_sub(pack_total(bot, thread));
    if threads > 0 {
        bank_withdraw_items(bot, bank, &[thread], threads)?;
    }
    Ok(())
}

/// Pieces one thread sews (`leather.rs2`: `%thread_used > 4`).
pub const THREAD_USES: u32 = 5;

/// Threads `pieces` need (one spare: the use count carries over).
fn threads_for(pieces: u32) -> u32 {
    pieces.div_ceil(THREAD_USES) + 1
}

/// x1 button of the verified `leather_crafting` grid (`tanner.rs2` style
/// mapping from `content/scripts/.../leather/leather.rs2`): gloves 116,
/// boots 119, vambraces 122, chaps 125, cowl 131, armour 113. Hard leather
/// sews direct (no modal), so it maps to nothing here.
fn sew_button(product_name: &str) -> Option<&'static str> {
    match product_name.to_lowercase().as_str() {
        "leather_gloves" => Some("leather_crafting:com_116"),
        "leather_boots" => Some("leather_crafting:com_119"),
        "leather_vambraces" => Some("leather_crafting:com_122"),
        "leather_chaps" => Some("leather_crafting:com_125"),
        "leather_cowl" => Some("leather_crafting:com_131"),
        "leather_armour" => Some("leather_crafting:com_113"),
        _ => None,
    }
}

/// Make 1/5/10 button (`press` 1/2/3) of a product: `leather.rs2` packs
/// each triple downwards from the x1 com (gloves 116 = 1, 115 = 5,
/// 114 = 10).
fn sew_press_button(product_name: &str, press: u8) -> Option<String> {
    let single = sew_button(product_name)?;
    let (grid, number) = single.rsplit_once("com_")?;
    let x1: u16 = number.parse().ok()?;
    Some(format!("{grid}com_{}", x1.checked_sub(u16::from(press.clamp(1, 3) - 1))?))
}

/// Needle, thread and the leather of one sewing run.
struct Sew {
    leather: u16,
    needle: u16,
    thread: u16,
}

/// Sew one press: needle on leather opens the grid, one Make press
/// covering the carried leather (`press::make_press`), then the server's
/// queue chains a piece every 2-3 ticks until the leather or the thread
/// runs out (`leather.rs2`); a level-up cut re-presses through the
/// caller's loop. Hard leather sews direct (no grid, one per click);
/// chat options or a counter answer when they speak. `due` (the
/// `--want` still due, `u32::MAX` without one) bounds the press and the
/// counter: never a Make 10 for 2 wanted gloves.
fn sew_batch(bot: &mut Bot, sew: &Sew, product_name: &str, due: u32) -> Result<(), ScriptError> {
    let had = pack_total(bot, sew.leather);
    let (button_press, items) = make_press(had, due);
    let (com, slot) = inv_slot(bot, sew.leather)?;
    let (use_com, use_slot) = inv_slot(bot, sew.needle)?;
    bot.op_held_u(sew.leather, slot, com, sew.needle, use_slot, use_com)?;
    let grid: Option<u16> = (bot.tables.com_id)("leather_crafting");
    let button: Option<u16> = sew_press_button(product_name, button_press).and_then(|name| (bot.tables.com_id)(&name));
    let target = bot.world.ticks + ITEM_TICKS;
    while bot.world.ticks < target {
        if !bot.chat_options().is_empty() {
            if match_option(&bot.chat_options(), product_name).is_none() {
                return Err(crate::fail(bot, format!("sew {product_name:?} matches no option")));
            }
            bot.chat_choose(product_name)?;
        } else if grid.is_some_and(|grid| bot.world.modal.as_ref().is_some_and(|modal| modal.interface_id == grid)) {
            let Some(com) = button else {
                return Err(ScriptError::Usage(format!("sew {product_name:?} has no verified grid button at {}", lifescape_sdk::logline::pos_lxz(bot.position()))));
            };
            bot.if_button(com)?;
            let thread = sew.thread;
            let chain = Chain { input: sew.leather, per_item: 1, items, stall_ticks: SEW_STALL_TICKS, tail_ticks: 1 };
            follow_chain(bot, &chain, move |bot: &Bot| pack_total(bot, thread) == 0)?;
            return if pack_total(bot, sew.leather) < had { Ok(()) } else { Err(crate::fail(bot, format!("{product_name} never sewed"))) };
        }
        if bot.world.count_dialog {
            bot.resume_pcount(count_answer(had, due))?;
        }
        bot.pump(2)?;
        if pack_total(bot, sew.leather) < had {
            return Ok(());
        }
    }
    Err(crate::fail(bot, format!("{product_name} never sewed")))
}

/// Silence after which a sewing chain reads as cut (a piece every 2-3
/// ticks: a level-up splash clears the queue).
const SEW_STALL_TICKS: u64 = 10;

#[cfg(test)]
mod tests {
    use super::{leather_recipe, DEFAULT_PRODUCT, HIDE, LEATHER, NEEDLE, TANNERS, THREAD};
    use crate::kit::pack::obj_id;
    use crate::tables_live::attach_live_tables;
    use lifescape_sdk::Bot;

    fn offline_bot() -> Bot {
        let mut bot = Bot::new("127.0.0.1", 43594, ".", ".");
        attach_live_tables(&mut bot);
        bot
    }

    /// Catalogue §5.6 F2P ladder comes from the dump (gloves 1 up to
    /// hardleather body 28, dragon rows excluded as members).
    #[test]
    fn leather_ladder_comes_from_gamedata() {
        for (product, level) in [("leather_gloves", 1), ("leather_boots", 7), ("leather_cowl", 9), ("leather_vambraces", 11), ("leather_armour", 14), ("leather_chaps", 18), ("hardleather_body", 28)] {
            let recipe = leather_recipe(product).unwrap_or_else(|| panic!("{product} recipe resolves"));
            assert_eq!(recipe.kind, "leather");
            assert_eq!(recipe.level, level, "{product} level");
            assert_eq!(recipe.members, Some(false), "{product} F2P");
            assert!(recipe.inputs.iter().any(|(name, _)| name == "leather" || name == "hard_leather"), "{product} eats leather, got {:?}", recipe.inputs);
        }
        assert!(leather_recipe("coif").is_none(), "members coif excluded");
        assert!(leather_recipe("LEATHER_GLOVES").is_some(), "case-insensitive");
        assert!(leather_recipe(DEFAULT_PRODUCT).is_some(), "default product resolves");
    }

    /// Live 2026-11-20 (shaw_sara, nina_rhodes: 15 « item 1733 is not in
    /// the backpack »): the load-end bank trip kept the task's objects
    /// only, banked the needle, and the next restock withdrew leather and
    /// thread but never the needle. The needle and the spare thread ride
    /// every load-end trip, with the task's own objects.
    #[test]
    fn the_needle_rides_the_load_end_bank_trip() {
        let kept = super::load_end_keep(1733, 1734, &[995]);
        assert!(kept.contains(&1733), "needle kept, got {kept:?}");
        assert!(kept.contains(&1734), "spare thread kept, got {kept:?}");
        assert!(kept.contains(&995), "task objects kept, got {kept:?}");
    }

    /// Tools, hide, leather and tanners all resolve through live tables.
    #[test]
    fn one_thread_serves_five_pieces() {
        assert_eq!(super::threads_for(26), 7);
        assert_eq!(super::threads_for(5), 2);
        assert_eq!(super::threads_for(0), 1);
    }

    #[test]
    fn tanner_inputs_resolve() {
        let bot = offline_bot();
        for name in [NEEDLE, THREAD, HIDE, LEATHER, "hard_leather"] {
            assert!(obj_id(&bot, name).is_ok(), "{name} resolves");
        }
        let npcs = lifescape_gamedata::npcs_by_name(TANNERS[0]);
        assert!(!npcs.is_empty(), "a tanner NPC exists");
    }

    /// Sew buttons come from `leather.rs2` (x1 of each F2P product);
    /// hard leather sews direct, so it maps to nothing.
    #[test]
    fn sew_buttons_match_the_server_script() {
        for (product, com) in [
            ("leather_gloves", "leather_crafting:com_116"),
            ("leather_boots", "leather_crafting:com_119"),
            ("leather_vambraces", "leather_crafting:com_122"),
            ("leather_chaps", "leather_crafting:com_125"),
            ("leather_cowl", "leather_crafting:com_131"),
            ("leather_armour", "leather_crafting:com_113"),
        ] {
            assert_eq!(super::sew_button(product), Some(com), "{product} button");
            let bot = offline_bot();
            assert!((bot.tables.com_id)(com).is_some(), "{com} resolves");
            let ten = super::sew_press_button(product, 3).expect("Make 10 button");
            assert!((bot.tables.com_id)(&ten).is_some(), "{ten} resolves");
        }
        assert_eq!(super::sew_button("hardleather_body"), None, "hard sews direct");
        assert_eq!(super::sew_button("LEATHER_GLOVES"), Some("leather_crafting:com_116"), "case-insensitive");
        // Make 5 / Make 10 sit right below x1 (`leather.rs2` triples).
        assert_eq!(super::sew_press_button("leather_gloves", 3).as_deref(), Some("leather_crafting:com_114"));
        assert_eq!(super::sew_press_button("leather_vambraces", 2).as_deref(), Some("leather_crafting:com_121"));
        assert_eq!(super::sew_press_button("leather_armour", 3).as_deref(), Some("leather_crafting:com_111"));
        assert_eq!(super::sew_press_button("hardleather_body", 3), None, "hard sews direct");
    }
}

//! Dyeing capes and mixing dyes: item on item, inventory only, no station
//! and no interface (`dye_cape.rs2`: a dye used on a cape of ANOTHER colour
//! gives the dye's colour cape, 1 dye + 1 cape, 2.5 Crafting XP, no level;
//! one primary dye used on another gives the secondary dye, no XP).
//! User 2026-12-07: « les bots doivent pouvoir teindre les capes s'ils en
//! ont envie ou si ça rapporte de la thune ».
//!
//! Process: poste aucun (inventaire) · action utiliser teinture sur cape /
//! teinture · interface directe · intrants teinture + cape d'une autre
//! couleur (rouge de préférence) ou deux teintures · produits cape teinte
//! ou teinture secondaire.

#![forbid(unsafe_code)]

use lifescape_sdk::Bot;

use crate::kit::bank::{bank_trip, bank_withdraw_items, nearest_bank};
use crate::kit::cycle::{resolve_keep, run, StepControl};
use crate::kit::pack::{free_slots, obj_id, pack_total};
use crate::kit::survival::{check_events, is_death_abort, wait_pack_streamed};
use crate::quests::common::inv_slot;
use crate::{ScriptError, ScriptResult};

/// Capes of the F2P colours (the Varrock shops sell the red one, the only
/// base `recipe_for` dyes).
pub const CAPES: [&str; 6] = ["red_cape", "blue_cape", "yellow_cape", "green_cape", "purple_cape", "orange_cape"];
/// Dyed capes: product, dye. Red is no row: red + red dye does nothing
/// (the dumped self-loop is no way, `item_sources`).
pub const DYE_CAPES: [(&str, &str); 5] = [("blue_cape", "bluedye"), ("yellow_cape", "yellowdye"), ("green_cape", "greendye"), ("purple_cape", "purpledye"), ("orange_cape", "orangedye")];
/// Mixed dyes: product, the two primaries.
pub const DYE_MIXES: [(&str, &str, &str); 3] = [("orangedye", "reddye", "yellowdye"), ("greendye", "bluedye", "yellowdye"), ("purpledye", "reddye", "bluedye")];

/// One recipe: the product, the dye used, and the base it is used on
/// (candidates in preference order).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recipe {
    pub product: &'static str,
    pub dye: &'static str,
    pub bases: Vec<&'static str>,
}

/// Recipe of `product` (`None` for anything this script does not make).
/// A cape is dyed from a RED cape only, the base the planner counts
/// (`mix:<cape>` inputs): any other colour works in game, but a blue cape
/// in the bank may be the bot's own gear or a lot it sells.
pub fn recipe_for(product: &str) -> Option<Recipe> {
    if let Some((name, dye)) = DYE_CAPES.iter().find(|(name, _)| name.eq_ignore_ascii_case(product)) {
        return Some(Recipe { product: name, dye, bases: vec!["red_cape"] });
    }
    DYE_MIXES.iter().find(|(name, _, _)| name.eq_ignore_ascii_case(product)).map(|(name, dye, other)| Recipe { product: name, dye, bases: vec![*other] })
}

/// Make banked loads in the open session: `mix <product> [count]`
/// (0 = forever). A missing input blocks by name.
pub fn run_mix(bot: &mut Bot, args: &[String]) -> ScriptResult {
    let (resource, rest) = crate::kit::cycle::split_resource(args);
    let spec = crate::kit::cycle::parse_cli("mix", &rest)?;
    if spec.allow_paid {
        bot.allow_paid = true;
        bot.log("toll gates allowed for this run");
    }
    bot.allow_shop = spec.allow_shop;
    let task_keep = resolve_keep(bot, &spec)?;
    wait_pack_streamed(bot)?;
    check_events(bot)?;
    let product_name = resource.as_deref().unwrap_or("blue_cape");
    let recipe = recipe_for(product_name).ok_or_else(|| ScriptError::Usage(format!("no F2P dye or dyed cape named {product_name:?} at {}", lifescape_sdk::logline::pos_lxz(bot.position()))))?;
    let dye = obj_id(bot, recipe.dye)?;
    let mut bases: Vec<u16> = Vec::new();
    for name in &recipe.bases {
        bases.push(obj_id(bot, name)?);
    }
    let product = obj_id(bot, recipe.product)?;
    let mut bank = nearest_bank(bot)?;
    bot.log(&format!("bank at ({},{})", bank.x, bank.z));
    let mut keep_mix: Vec<u16> = vec![dye];
    keep_mix.extend(bases.iter().copied());
    keep_mix.extend(task_keep.iter().copied());
    bank_trip(bot, &bank, &keep_mix, 0)?;
    fill_mix(bot, &bank, dye, &bases)?;
    check_stock(bot, &recipe, dye, &bases)?;
    run(bot, &spec, |step_bot, state| {
        check_events(step_bot)?;
        if pack_total(step_bot, dye) == 0 || held(step_bot, &bases) == 0 {
            bank_trip(step_bot, &bank, &keep_mix, 0)?;
            fill_mix(step_bot, &bank, dye, &bases)?;
            check_stock(step_bot, &recipe, dye, &bases)?;
        }
        let before = pack_total(step_bot, product);
        while pack_total(step_bot, dye) > 0 && held(step_bot, &bases) > 0 && !state.want_met(step_bot, &spec) {
            let Some(base) = bases.iter().copied().find(|base| pack_total(step_bot, *base) > 0) else { break };
            match mix_one(step_bot, dye, base, recipe.product) {
                Err(error) if is_death_abort(&error) => {
                    step_bot.warn("died mixing, restocking to retry");
                    return Ok(StepControl::Continue);
                }
                Err(error) => return Err(error),
                Ok(()) => {}
            }
        }
        let made = pack_total(step_bot, product).saturating_sub(before);
        bank = nearest_bank(step_bot)?;
        bank_trip(step_bot, &bank, &task_keep, 0)?;
        Ok(state.load_done(step_bot, &format!("mixed {made} {}", recipe.product)))
    })
}

fn held(bot: &Bot, ids: &[u16]) -> u32 {
    ids.iter().map(|id| pack_total(bot, *id)).sum()
}

/// A missing input blocks by name: the dye first, then the preferred base.
fn check_stock(bot: &Bot, recipe: &Recipe, dye: u16, bases: &[u16]) -> Result<(), ScriptError> {
    if pack_total(bot, dye) == 0 {
        return Err(ScriptError::Blocked { missing: vec![recipe.dye.to_string()] });
    }
    if held(bot, bases) == 0 {
        return Err(ScriptError::Blocked { missing: vec![recipe.bases[0].to_string()] });
    }
    Ok(())
}

/// Top the pack up with dyes and bases, one of each per pair. The red cape
/// is asked first, any other colour fills the rest.
fn fill_mix(bot: &mut Bot, bank: &lifescape_gamedata::banks::Bank, dye: u16, bases: &[u16]) -> Result<(), ScriptError> {
    let mut ids = vec![dye];
    ids.extend(bases.iter().copied());
    if !crate::kit::withdraw::reach_bank_for(bot, bank, &ids)? {
        return Ok(());
    }
    let (dyes, capes) = pair_load(free_slots(bot) as u32, pack_total(bot, dye), held(bot, bases));
    if dyes > 0 {
        bank_withdraw_items(bot, bank, &[dye], dyes)?;
    }
    if capes > 0 {
        let mut left = capes;
        for base in bases {
            if left == 0 {
                break;
            }
            left = left.saturating_sub(bank_withdraw_items(bot, bank, &[*base], left)?);
        }
    }
    // An open bank reads as an unexpected interface at the first use.
    if bot.world.modal.is_some() {
        bot.close_modal()?;
        bot.pump(2)?;
    }
    Ok(())
}

/// Dyes and bases to withdraw so the pack holds as many of each.
fn pair_load(free: u32, dyes: u32, bases: u32) -> (u32, u32) {
    let pairs = (free + dyes + bases) / 2;
    (pairs.saturating_sub(dyes), pairs.saturating_sub(bases))
}

/// Use the dye on the base: direct click, no dialogue; any chat option or
/// counter is loud.
fn mix_one(bot: &mut Bot, dye: u16, base: u16, product_name: &str) -> Result<(), ScriptError> {
    let had = pack_total(bot, dye);
    let (com, slot) = inv_slot(bot, dye)?;
    let (use_com, use_slot) = inv_slot(bot, base)?;
    bot.op_held_u(dye, slot, com, base, use_slot, use_com)?;
    let target = bot.world.ticks + 40;
    while bot.world.ticks < target {
        if !bot.chat_options().is_empty() || bot.world.count_dialog || bot.world.modal.is_some() {
            return Err(crate::fail(bot, format!("mixing {product_name} opened an interface")));
        }
        bot.pump(2)?;
        if pack_total(bot, dye) < had {
            return Ok(());
        }
    }
    Err(crate::fail(bot, format!("{product_name} never mixed")))
}

#[cfg(test)]
mod tests {
    use super::{pair_load, recipe_for, CAPES, DYE_CAPES, DYE_MIXES};
    use crate::kit::pack::obj_id;
    use crate::tables_live::attach_live_tables;
    use lifescape_gamedata::obtain::{ways, WayKind};
    use lifescape_sdk::Bot;

    /// Every recipe of the table is a Mix way of the dump with the same
    /// inputs, and every Mix way of the dump is in the table.
    #[test]
    fn mix_rows_match_config_recipes() {
        for (cape, dye) in DYE_CAPES {
            let way = ways(cape).into_iter().find(|way| way.kind == WayKind::Mix).unwrap_or_else(|| panic!("{cape} has a Mix way"));
            let names: Vec<&str> = way.inputs.iter().map(|(name, _)| name.as_str()).collect();
            assert!(names.contains(&dye), "{cape} uses {dye}");
            assert!(names.contains(&"red_cape"), "{cape} dyes a red cape");
        }
        for (dye, first, second) in DYE_MIXES {
            let way = ways(dye).into_iter().find(|way| way.kind == WayKind::Mix).unwrap_or_else(|| panic!("{dye} has a Mix way"));
            let names: Vec<&str> = way.inputs.iter().map(|(name, _)| name.as_str()).collect();
            assert_eq!(names, vec![first, second], "{dye} inputs");
        }
        for cape in CAPES {
            let known = DYE_CAPES.iter().any(|(name, _)| *name == cape);
            let way = ways(cape).into_iter().any(|way| way.kind == WayKind::Mix);
            assert_eq!(known, way, "{cape}: table and dump agree (red has no self-loop way)");
        }
    }

    /// A cape is dyed from any other colour, red first; a dye from the
    /// other primary; unknown names make nothing.
    #[test]
    fn recipes_pick_bases() {
        let blue = recipe_for("blue_cape").expect("blue");
        assert_eq!(blue.dye, "bluedye");
        assert_eq!(blue.bases, vec!["red_cape"], "only the red cape the planner counts, never a cape the bot keeps");
        assert_eq!(recipe_for("greendye").expect("green").bases, vec!["yellowdye"]);
        assert!(recipe_for("red_cape").is_none());
        assert!(recipe_for("yellowdye").is_none(), "primaries come from Aggie");
    }

    #[test]
    fn a_load_pairs_dyes_with_bases() {
        assert_eq!(pair_load(26, 0, 0), (13, 13));
        assert_eq!(pair_load(0, 5, 5), (0, 0));
    }

    /// Every name resolves through live tables.
    #[test]
    fn names_resolve() {
        let mut bot = Bot::new("127.0.0.1", 43594, ".", ".");
        attach_live_tables(&mut bot);
        for cape in CAPES {
            assert!(obj_id(&bot, cape).is_ok(), "{cape}");
        }
        for (_, dye) in DYE_CAPES {
            assert!(obj_id(&bot, dye).is_ok(), "{dye}");
        }
        for (product, first, second) in DYE_MIXES {
            for name in [product, first, second] {
                assert!(obj_id(&bot, name).is_ok(), "{name}");
            }
        }
    }
}

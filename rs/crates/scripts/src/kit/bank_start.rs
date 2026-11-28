//! Task start: bank what the previous task left in the pack (re-exported
//! by `kit::bank`).

use lifescape_gamedata as knowledge;
use lifescape_sdk::Bot;

use crate::kit::bank::{bank_trip, nearest_bank};
use crate::kit::pack::{obj_id, pack_slots};
use crate::ScriptError;

/// Pack object ids that a task start must bank: in neither `keep` (the
/// tool spec, bait, brain keep) nor `products` (what the run gathers, so a
/// relaunch finishes its partial load first). Sorted, deduplicated.
pub fn start_leftovers(carried: &[u16], keep: &[u16], products: &[u16]) -> Vec<u16> {
    let mut left: Vec<u16> = carried.iter().copied().filter(|id| !keep.contains(id) && !products.contains(id)).collect();
    left.sort_unstable();
    left.dedup();
    left
}

/// At a gather task's start, bank whatever the previous task left in the
/// pack before anything else (fares, tool restore, departure). Live case
/// luke_hill 2026-11-28: a mining task ended with the rune pickaxe and 22
/// iron ores; the next task (lobster fishing on Karamja) fetched its fare
/// coins keeping the whole pack, sailed, and filled its slots with the old
/// ores after 5 lobsters, paying an extra boat round trip. `keep` is the
/// keep of the script's own per-load bank trip, `products` what it gathers.
/// The bot is still where the last task left it, so the nearest bank is
/// used; a clean pack costs no move at all.
pub fn bank_leftovers_at_start(bot: &mut Bot, keep: &[u16], products: &[u16]) -> Result<(), ScriptError> {
    let mut effective_keep: Vec<u16> = keep.to_vec();
    if let Ok(coins) = obj_id(bot, "coins") {
        effective_keep.push(coins);
    }
    effective_keep.extend(bot.pack_holds());
    // Unbankable (`bank_trip` keeps it too): never a reason for a trip.
    if let Some(lamp) = (bot.tables.find_obj_by_name)("macro_genilamp") {
        effective_keep.push(lamp);
    }
    effective_keep.extend(products.iter().copied());
    let carried: Vec<u16> = pack_slots(bot).iter().map(|(_, (held, _))| *held).collect();
    let leftovers = start_leftovers(&carried, &effective_keep, &[]);
    if leftovers.is_empty() {
        return Ok(());
    }
    let names: Vec<String> = leftovers
        .iter()
        .map(|id| knowledge::obj_by_id(*id as usize).and_then(|entry| entry.name).map(str::to_string).unwrap_or_else(|| id.to_string()))
        .collect();
    bot.log(&format!("task start: banking {} leftover type(s) from the previous task: {}", leftovers.len(), names.join(", ")));
    let bank = nearest_bank(bot)?;
    bank_trip(bot, &bank, &effective_keep, 0)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::start_leftovers;

    /// luke_hill 2026-11-28: a foreign pickaxe and ores are leftovers; the
    /// run's own products, the keep and an empty pack are not.
    #[test]
    fn start_leftovers_pick_foreign_items() {
        assert_eq!(start_leftovers(&[9, 5, 9, 7], &[], &[]), vec![5, 7, 9]);
        assert_eq!(start_leftovers(&[1, 2, 3], &[1], &[3]), vec![2]);
        assert_eq!(start_leftovers(&[1, 3], &[1], &[3]), Vec::<u16>::new());
        assert_eq!(start_leftovers(&[], &[1], &[3]), Vec::<u16>::new());
    }
}

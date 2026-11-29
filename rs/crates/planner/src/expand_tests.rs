//! Unit tests of `expand` (split out, rule 4).

use super::{expand_goal, reach_method, resolve_ready, tranches, ReadyCtx};
use crate::model::{Archetype, GoalKind, Node, NodeKind, Profile};

fn profile() -> Profile {
    Profile::new(false, 0.72, 0.4, 7, Archetype::Producer)
}

#[test]
fn max_skills_expands_tranches_in_order() {
    let nodes = expand_goal(&GoalKind::MaxSkills { skills: vec!["fishing".to_string()], level: 40 }, &profile());
    let levels: Vec<u8> = nodes
        .iter()
        .filter_map(|node| match &node.kind {
            NodeKind::ReachLevel { level, .. } => Some(*level),
            _ => None,
        })
        .collect();
    assert_eq!(levels, vec![5, 10, 20, 25, 35, 40], "D21 tranches up to the goal");
    // Tranches chain linearly; the skeleton files each tranche's tackle
    // and bait in front of it (`skeleton_deps`).
    let reach: Vec<&Node> = nodes.iter().filter(|node| matches!(node.kind, NodeKind::ReachLevel { .. })).collect();
    for pair in reach.windows(2) {
        assert_eq!(pair[1].deps.first(), Some(&pair[0].id), "linear chain");
    }
    assert!(nodes.iter().all(|node| node.method.is_none()), "methods resolve at ready, not at creation");
}

#[test]
fn three_goals_expand() {
    let quest = expand_goal(&GoalKind::CompleteQuest { quest: "cook".to_string() }, &profile());
    assert!(quest.iter().any(|node| matches!(&node.kind, NodeKind::ObtainItems { item, .. } if item == "bucket_milk")), "milk sub-task");
    assert!(quest.iter().any(|node| matches!(&node.kind, NodeKind::ObtainItems { item, .. } if item == "pot_flour")), "flour sub-task");
    assert!(quest.iter().any(|node| matches!(&node.kind, NodeKind::CompleteQuest { quest } if quest == "cook")), "quest leaf");
    let leaf = quest.last().expect("leaf");
    assert_eq!(leaf.deps.len(), 3, "milk + egg + flour gate the quest");

    let rich = expand_goal(&GoalKind::GetRich, &profile());
    assert_eq!(rich.len(), 1);
    assert!(rich[0].alternatives.iter().all(|alt| alt.method.starts_with("gather:")), "producer money methods only");
    let post = expand_goal(&GoalKind::MakeMarket, &profile());
    assert_eq!(post.len(), 1);
    assert_eq!(post[0].alternatives.iter().map(|alt| alt.method.as_str()).collect::<Vec<_>>(), vec!["market:make"], "the maker's post");

    // Melee equipment is the ladder's (brain_gear): the goal only wears.
    let equip = expand_goal(&GoalKind::EquipBest { style: "melee".to_string() }, &profile());
    assert_eq!(equip.len(), 1, "the ladder buys melee pieces off the graph");
    assert!(matches!(equip[0].kind, NodeKind::EquipBest { .. }));
    let ranged = expand_goal(&GoalKind::EquipBest { style: "ranged".to_string() }, &profile());
    let leaf = ranged.last().expect("equip leaf");
    assert_eq!(leaf.deps.len(), ranged.len() - 1, "equip waits on every piece");
    assert!(ranged.iter().any(|node| matches!(&node.kind, NodeKind::ObtainItems { item, .. } if item.contains("bow"))), "a bow");
    assert!(ranged.iter().any(|node| matches!(&node.kind, NodeKind::ObtainItems { item, count } if item.contains("arrow") && *count == 100)), "arrows");
}

#[test]
fn tranche_resources_are_fixed() {
    assert_eq!(reach_method("fishing", 20), "gather:fishing/raw_trout");
    assert_eq!(reach_method("woodcutting", 30), "gather:woodcut/willow_logs");
    assert_eq!(reach_method("mining", 30), "gather:mining/coal");
    assert_eq!(tranches("fishing", 1, 40), vec![5, 10, 20, 25, 35, 40]);
}

/// P3.6: every skill owns its reach tiers and family methods (D21,
/// catalogue §8). Tiers never move without a catalogue reason.
#[test]
fn every_skill_owns_its_reach_tiers() {
    assert_eq!(tranches("firemaking", 1, 99), vec![15, 30, 60, 99]);
    // Smithing cuts at each anvil unlock that changes the pick (2026-11-14).
    let mut smithing = crate::training::smithing_cuts().to_vec();
    smithing.push(99);
    assert_eq!(tranches("smithing", 1, 99), smithing);
    assert_eq!(tranches("crafting", 1, 99), vec![5, 7, 8, 16, 20, 27, 34, 43, 70, 99]);
    assert_eq!(tranches("runecraft", 1, 99), vec![2, 5, 9, 14, 20, 99]);
    assert_eq!(tranches("prayer", 1, 99), vec![10, 20, 30, 40, 99], "banked bones, then big bones");
    assert_eq!(tranches("magic", 1, 99), vec![10, 20, 21, 25, 30, 35, 40, 45, 50, 55, 60, 65, 70, 75, 80, 85, 90, 95, 99]);
    assert_eq!(reach_method("firemaking", 30), "fire:willow_logs");
    // Smelt then hammer (2026-11-14): the static product of the best metal.
    assert_eq!(reach_method("smithing", 30), "smith:steel_dagger");
    assert_eq!(reach_method("smithing", 1), "smith:bronze_dagger");
    assert_eq!(reach_method("crafting", 1), "spin:ball_of_wool");
    assert_eq!(reach_method("crafting", 7), "pottery:piedish", "the object name (fire_piedish)");
    assert_eq!(reach_method("crafting", 8), "jewelry:unstrung_gold_amulet", "object names, the furnace casts unstrung");
    assert_eq!(reach_method("crafting", 70), "jewelry:unstrung_diamond_amulet");
    assert_eq!(reach_method("crafting", 16), "jewelry:nostringstar");
    assert_eq!(reach_method("cooking", 30), "cook/raw_salmon", "lobster needs cooking 40");
    assert_eq!(reach_method("cooking", 40), "cook/raw_salmon", "raw lobster is Karamja water: the tier stays on the mainland");
    assert_eq!(reach_method("fishing", 35), "gather:fishing/raw_salmon", "no Karamja water: never safe");
    assert_eq!(reach_method("woodcutting", 45), "gather:woodcut/willow_logs", "maples have no F2P site");
    assert_eq!(reach_method("runecraft", 9), "runecraft:earthrune");
    assert_eq!(reach_method("prayer", 1), "bury:bones");
    assert_eq!(reach_method("prayer", 20), "bury:big_bones");
    // User 2026-11-20: archers and mages climb the camps like melee (the
    // ladder picks from the live levels, gear, hitpoints and food).
    assert_eq!(reach_method("ranged", 20), "fight:ranged/ladder");
    assert_eq!(reach_method("ranged", 9), "fight:ranged/chickens");
    assert_eq!(reach_method("magic", 20), "fight:magic/wind_bolt/ladder", "the best spell open at the start");
    assert_eq!(reach_method("magic", 60), "fight:magic/fire_blast/ladder");
    assert_eq!(reach_method("magic", 1), "fight:magic/wind_strike/chickens");
}

/// Runecraft tranches work the best rune whose talisman the brain can
/// actually obtain (2026-11-14): air comes with Rune Mysteries, earth
/// from men (1.56 %/kill), body from guards (3.12 %). Mind (imps,
/// wizards), water and fire (wizards, dark wizards) drop only from
/// casters; since the caster camps (2026-11-28, `gamedata::caster_camps`,
/// the mage robes' farm) a bot that survives the spell farms them too, so
/// every tier is open.
#[test]
fn runecraft_tranches_work_obtainable_talismans() {
    assert_eq!(reach_method("runecraft", 1), "runecraft:airrune");
    assert_eq!(reach_method("runecraft", 2), "runecraft:mindrune", "mind talisman from the wizards");
    assert_eq!(reach_method("runecraft", 5), "runecraft:waterrune", "water talisman from the dark wizards");
    assert_eq!(reach_method("runecraft", 14), "runecraft:firerune");
    assert_eq!(reach_method("runecraft", 20), "runecraft:bodyrune");
    for level in 1..=98u8 {
        let method = reach_method("runecraft", level);
        let rune = method.strip_prefix("runecraft:").expect("runecraft method");
        let talisman = crate::tools::rune_talisman(rune).expect("talisman");
        assert!(crate::tranches::talisman_obtainable(&talisman), "{level}: {method} needs {talisman}");
    }
}

#[test]
fn iron_never_lists_market() {
    let iron = Profile::new(true, 0.9, 0.4, 7, Archetype::Producer);
    let nodes = expand_goal(&GoalKind::Obtain { item: "feather".to_string(), count: 100 }, &iron);
    assert!(nodes[0].alternatives.iter().all(|alt| alt.method != "market:buy"), "no market for Iron");
    let post = expand_goal(&GoalKind::MakeMarket, &iron);
    assert!(post[0].alternatives.is_empty(), "Iron never makes a market");
}

#[test]
fn tools_never_farm_shops_instead() {
    // A net comes from shops, never from the field: the farm leg
    // must not exist, or the brain would hunt chickens for tackle.
    let nodes = expand_goal(&GoalKind::Obtain { item: "net".to_string(), count: 1 }, &profile());
    let methods: Vec<&str> = nodes[0].alternatives.iter().map(|alt| alt.method.as_str()).collect();
    assert!(!methods.iter().any(|method| method.starts_with("farm:")), "nets never farm, got {methods:?}");
    assert!(methods.contains(&"shop:buy"), "nets come from shops, got {methods:?}");
    // Feathers drop from chickens: the farm leg stays.
    let feather = expand_goal(&GoalKind::Obtain { item: "feather".to_string(), count: 100 }, &profile());
    assert!(feather[0].alternatives.iter().any(|alt| alt.method == "farm:feather"), "feathers farm");
}

#[test]
fn access_area_derives_guild_deps() {
    // Cooks: cooking 32 chain plus the toque to obtain, gating the
    // access node; mining: level only, no uniform; champions: the
    // cheapest QP rung; unknown zones stay bare (no known gate).
    let cooks = expand_goal(&GoalKind::AccessArea { area: "cooks_guild".to_string() }, &profile());
    let leaf = cooks.last().expect("access leaf");
    assert!(matches!(leaf.kind, NodeKind::AccessArea { .. }), "leaf accesses, got {:?}", leaf.kind);
    assert!(!leaf.deps.is_empty(), "guild gate leaves no depless node");
    assert!(cooks.iter().any(|node| matches!(&node.kind, NodeKind::ReachLevel { skill, level } if skill == "cooking" && *level == 32)));
    assert!(cooks.iter().any(|node| matches!(&node.kind, NodeKind::ObtainItems { item, .. } if item == "chefs_hat")));
    let mining = expand_goal(&GoalKind::AccessArea { area: "mining_guild".to_string() }, &profile());
    let leaf = mining.last().expect("access leaf");
    assert!(!leaf.deps.is_empty(), "level gate leaves no depless node");
    assert!(mining.iter().any(|node| matches!(&node.kind, NodeKind::ReachLevel { skill, level } if skill == "mining" && *level == 60)));
    assert_eq!(leaf.deps.len(), 1, "the mining guild asks the level only, no uniform: {:?}", leaf.deps);
    let champions = expand_goal(&GoalKind::AccessArea { area: "champions_guild".to_string() }, &profile());
    let leaf = champions.last().expect("access leaf");
    assert!(!leaf.deps.is_empty(), "qp gate leaves no depless node");
    assert!(champions.iter().any(|node| matches!(&node.kind, NodeKind::CompleteQuest { quest } if quest == "cook")));
    let bare = expand_goal(&GoalKind::AccessArea { area: "karamja".to_string() }, &profile());
    assert_eq!(bare.len(), 1, "unknown zone stays bare, got {bare:?}");
}

#[test]
fn space_cleanup_locks_its_method() {
    let mut node = Node::new("n5", NodeKind::SpaceCleanup, Vec::new(), 0);
    resolve_ready(&mut node, &ReadyCtx::blind(0.5));
    assert_eq!(node.method.as_deref(), Some("space:cleanup"), "cleanup resolves directly");
}

#[test]
fn ready_resolution_prices_and_picks() {
    // PRD3 lot 4: a covered ask is taken — by a bid at the ask while the
    // bot produces (2026-11-13: never idle on a handover); without one the
    // bot produces with a standing bid beside it (D-B); broke, it still
    // produces; an object it cannot make is bought and waited for.
    let mut nodes = expand_goal(&GoalKind::Obtain { item: "feather".to_string(), count: 200 }, &profile());
    let mut ctx = ReadyCtx::blind(0.72);
    ctx.coins_per_tick = 0.5;
    ctx.price = 3;
    ctx.shop_price = 5;
    ctx.yield_per_6000 = 3500.0;
    ctx.coins = 100000;
    ctx.best_ask = Some(3);
    resolve_ready(&mut nodes[0], &ctx);
    assert_eq!(nodes[0].method.as_deref(), Some("farm:feather"), "covered ask: produce meanwhile");
    assert!(nodes[0].alternatives.iter().any(|alt| alt.method == "market:bid"), "the bid takes the ask beside it");
    assert!(nodes[0].alternatives.iter().any(|alt| alt.est_ticks > 0), "estimates fill au plus tard");

    let mut no_ask = nodes[0].clone();
    no_ask.method = None;
    let mut quiet = ctx.clone();
    quiet.best_ask = None;
    resolve_ready(&mut no_ask, &quiet);
    // User 2026-11-15: no player sells and the fishing shop does, within
    // the wallet: the keeper (Port Sarim feathers, a 2004 habit).
    assert_eq!(no_ask.method.as_deref(), Some("shop:buy"), "no seller: the keeper");
    let mut dear = quiet.clone();
    dear.shop_price = 2_000;
    let mut no_shop = nodes[0].clone();
    no_shop.method = None;
    resolve_ready(&mut no_shop, &dear);
    assert_eq!(no_shop.method.as_deref(), Some("farm:feather"), "a keeper the wallet cannot pay: produce it");
    assert!(no_shop.alternatives.iter().any(|alt| alt.method == "market:bid"), "standing bid beside production");

    let mut broke = quiet.clone();
    broke.coins = 0;
    let mut skint = nodes[0].clone();
    skint.method = None;
    resolve_ready(&mut skint, &broke);
    assert_eq!(skint.method.as_deref(), Some("farm:feather"), "broke bots produce");
    assert!(!skint.alternatives.iter().any(|alt| alt.method == "market:bid"), "no coins, no bid");

    // Live 2026-11-12: 340 raw chickens resting at 1 coin, a
    // cook with 25 coins needing 100 hunted chickens instead. A wallet
    // covering part of the need takes that part at the ask.
    let mut thin = ctx.clone();
    thin.coins = 25;
    thin.best_ask = Some(1);
    thin.price = 1;
    let mut partial = nodes[0].clone();
    partial.method = None;
    resolve_ready(&mut partial, &thin);
    assert_eq!(partial.method.as_deref(), Some("farm:feather"), "the bot produces the rest meanwhile");
    assert!(partial.alternatives.iter().any(|alt| alt.method == "market:bid"), "the covered part is bid at the ask");
    assert_eq!(crate::resolve_obtain::buy_quantity(&thin, 200), 25, "the wallet caps the order");
    let mut stocked = thin.clone();
    stocked.held = 190;
    assert_eq!(crate::resolve_obtain::buy_quantity(&stocked, 200), 10, "only what is still missing");
    // No fair-price cap (user decision 2026-11-14): an ask far above the
    // reference is still taken when the wallet pays it, beside production.
    let mut dear = thin.clone();
    dear.best_ask = Some(21);
    dear.coins = 25;
    let mut steep = nodes[0].clone();
    steep.method = None;
    resolve_ready(&mut steep, &dear);
    assert_eq!(steep.method.as_deref(), Some("farm:feather"), "the bot produces the rest meanwhile");
    assert!(steep.alternatives.iter().any(|alt| alt.method == "market:bid"), "a 21-coin ask on a 1-coin reference is bid: the wallet is the only cap");
    assert_eq!(crate::resolve_obtain::bid_ceiling(&dear, 1), 25, "the whole wallet, never min(3 x ref, 20)");
    assert_eq!(crate::resolve_obtain::bid_ceiling(&dear, 5), 5, "coins over quantity");

    // A net is not producible: the merchant sells it (D-A), never the field.
    let mut net = expand_goal(&GoalKind::Obtain { item: "net".to_string(), count: 1 }, &profile());
    resolve_ready(&mut net[0], &quiet);
    assert!(matches!(net[0].method.as_deref(), Some("shop:buy") | Some("market:buy")), "nets never farm, got {:?}", net[0].method);
}

/// PRD3 lot 4: nothing workable, nothing affordable: the block names
/// what unlocks a way (skill level, then coins), never a silent skip.
#[test]
fn obtain_blocks_on_level_then_coins() {
    use crate::model::NodeStatus;
    let mut sword = expand_goal(&GoalKind::Obtain { item: "bronze_sword".to_string(), count: 1 }, &profile());
    let mut ctx = ReadyCtx::blind(0.5);
    ctx.levels = vec![("smithing".to_string(), 1)];
    ctx.coins = 0;
    resolve_ready(&mut sword[0], &ctx);
    assert!(
        matches!(&sword[0].status, NodeStatus::Blocked { reason } if reason == "missing:level:smithing:4"),
        "the bronze sword smiths at 4 (dump), got {:?}",
        sword[0].status
    );
    let mut ready_sword = expand_goal(&GoalKind::Obtain { item: "bronze_sword".to_string(), count: 1 }, &profile());
    ctx.levels = vec![("smithing".to_string(), 4)];
    ctx.tools = vec!["hammer".to_string()];
    // A sword dearer than the smith's hour: smithing is cheaper than buying.
    ctx.price = 1_000_000;
    resolve_ready(&mut ready_sword[0], &ctx);
    assert_eq!(ready_sword[0].method.as_deref(), Some("smith:bronze_sword"), "at 4 it smiths: {:?}", ready_sword[0].status);

    let mut plate = expand_goal(&GoalKind::Obtain { item: "steel_platebody".to_string(), count: 1 }, &profile());
    resolve_ready(&mut plate[0], &ctx);
    assert!(
        matches!(&plate[0].status, NodeStatus::Blocked { reason } if reason.starts_with("missing:level:smithing:")),
        "steel plate needs smithing levels first, got {:?}",
        plate[0].status
    );

    let mut runes = expand_goal(&GoalKind::Obtain { item: "naturerune".to_string(), count: 10 }, &profile());
    let mut weak = ReadyCtx::blind(0.5);
    weak.coins = 0;
    weak.yield_per_6000 = 300.0;
    resolve_ready(&mut runes[0], &weak);
    // Nature runes drop from wizards: farmable, so the drop farm runs.
    assert_eq!(runes[0].method.as_deref(), Some("farm:naturerune"), "got {:?}", runes[0].status);
}

/// t04: a net in the pack and no coins, handed sardines, never
/// touches the rod it lacks — the planner drops the tranche for
/// the workable one (or blocks typed when nothing works).
#[test]
fn tool_gate_drops_unworkable_tranches() {
    use super::{method_feasible, required_tool};
    use crate::model::NodeStatus;
    fn sardine_node() -> Node {
        let mut node = Node::new(
            "n1",
            NodeKind::ReachLevel { skill: "fishing".to_string(), level: 5 },
            Vec::new(),
            5,
        );
        node.alternatives.push(crate::model::Alternative {
            method: "gather:fishing/raw_sardine".to_string(),
            est_ticks: 0,
            est_coins: 0,
        });
        node
    }
    // The table names rod plus bait for sardines, net alone for shrimp.
    let need = required_tool("gather:fishing/raw_sardine").expect("sardines need gear");
    assert_eq!((need.tools, need.consumables), (vec!["fishing_rod".to_string()], vec!["fishing_bait".to_string()]));
    assert_eq!(required_tool("gather:fishing/raw_shrimp").expect("shrimp needs gear").first(), "net");
    assert!(required_tool("fight:melee/cows").is_none(), "melee needs no gear");
    let bow = required_tool("fight:ranged/cows").expect("ranged needs a bow");
    assert_eq!((bow.tools, bow.consumables), (vec!["shortbow".to_string()], vec!["bronze_arrow".to_string()]));
    let runes = required_tool("fight:magic/cows").expect("magic needs runes");
    let mut consumed = runes.consumables.clone();
    consumed.sort();
    assert_eq!(consumed, vec!["airrune".to_string(), "mindrune".to_string()]);
    assert_eq!(required_tool("gather:sheep/wool").expect("shears").first(), "shears");

    // Rod-less and broke: sardines unworkable. No substitute method
    // (rule 7): the node blocks typed on the rod, the brain files the
    // obtain sub-task.
    let mut with_net = sardine_node();
    let mut ctx = ReadyCtx::blind(0.5);
    ctx.tools = vec!["net".to_string()];
    assert!(!method_feasible("gather:fishing/raw_sardine", &ctx), "no rod, no bait, no coins");
    assert!(method_feasible("gather:fishing/raw_shrimp", &ctx), "the net works");
    resolve_ready(&mut with_net, &ctx);
    assert_eq!(with_net.method, None, "no substitute, got {:?}", with_net.method);
    assert!(
        matches!(&with_net.status, NodeStatus::Blocked { reason } if reason == "missing:fishing_rod"),
        "blocked on the rod, got {:?}",
        with_net.status
    );
    // Rod carried, bait missing: the bait is what blocks.
    let mut with_rod = sardine_node();
    ctx.tools = vec!["fishing_rod".to_string()];
    resolve_ready(&mut with_rod, &ctx);
    assert!(matches!(&with_rod.status, NodeStatus::Blocked { reason } if reason == "missing:fishing_bait"), "got {:?}", with_rod.status);

    // Same empty pack but funded: the rod is shop stock, yet no executor
    // buys its own gear (commit 44bde31): the rod still blocks, its
    // obtain leg buys it before the launch; rod and bait held, it runs.
    let mut funded = sardine_node();
    let mut rich = ReadyCtx::blind(0.5);
    rich.coins = 100;
    assert!(!method_feasible("gather:fishing/raw_sardine", &rich), "nothing held");
    resolve_ready(&mut funded, &rich);
    assert!(matches!(&funded.status, NodeStatus::Blocked { reason } if reason == "missing:fishing_rod"), "got {:?}", funded.status);
    rich.tools = vec!["fishing_bait".to_string(), "fishing_rod".to_string()];
    let mut baited = sardine_node();
    resolve_ready(&mut baited, &rich);
    assert_eq!(baited.method.as_deref(), Some("gather:fishing/raw_sardine"), "held gear keeps the tranche");

    // Nothing carried, nothing funded, no shop: typed block naming
    // the missing tool (the obtain chain funds it), never Usage,
    // never a silent skip.
    let mut broke = sardine_node();
    let mut dry = ReadyCtx::blind(0.5);
    dry.allow_shop = false;
    resolve_ready(&mut broke, &dry);
    assert!(broke.method.is_none(), "no method locks, got {:?}", broke.method);
    assert!(
        matches!(&broke.status, NodeStatus::Blocked { reason } if reason == "missing:fishing_rod"),
        "blocked names the rod, got {:?}",
        broke.status
    );
}

/// Bank contents unseen this session: a tool may be banked, so the
/// gate never blocks on it (the script restores it or blocks typed).
#[test]
fn unseen_bank_never_blocks_on_a_tool() {
    let mut node = Node::new("n1", NodeKind::ReachLevel { skill: "fishing".to_string(), level: 5 }, Vec::new(), 5);
    node.alternatives.push(crate::model::Alternative { method: "gather:fishing/raw_shrimp".to_string(), est_ticks: 0, est_coins: 0 });
    let mut ctx = ReadyCtx::blind(0.5);
    ctx.bank_known = false;
    resolve_ready(&mut node, &ctx);
    assert_eq!(node.method.as_deref(), Some("gather:fishing/raw_shrimp"), "got {:?}", node.status);
    let mut seen = Node::new("n2", NodeKind::ReachLevel { skill: "fishing".to_string(), level: 5 }, Vec::new(), 5);
    seen.alternatives.push(crate::model::Alternative { method: "gather:fishing/raw_shrimp".to_string(), est_ticks: 0, est_coins: 0 });
    ctx.bank_known = true;
    ctx.allow_shop = false;
    resolve_ready(&mut seen, &ctx);
    assert!(matches!(&seen.status, crate::model::NodeStatus::Blocked { reason } if reason == "missing:net"), "seen and empty blocks, got {:?}", seen.status);
}

/// Every combat tranche names a real `combat_spots` key: an unknown
/// key used to send melee to its auto pick (goblins, cows: deaths).
#[test]
fn combat_tranches_name_real_spots() {
    for skill in ["attack", "strength", "defence", "hitpoints", "ranged", "magic"] {
        for level in [1u8, 9, 10, 20, 30, 40] {
            let method = reach_method(skill, level);
            let spot = method.rsplit('/').next().expect("spot part");
            let ladder = spot == crate::tranches::MELEE_LADDER && level >= 10;
            assert!(ladder || lifescape_gamedata::combat_spots::by_key(spot).is_some(), "{skill} {level}: {method} names no spot");
        }
    }
}

/// Each reach tranche works the tier open at its start level: a
/// level-1 fisher never gets sardines (level 5) or lobsters (40).
#[test]
fn reach_tranches_work_the_tier_open_at_their_start() {
    let mut counter = 0;
    let mut after = String::new();
    let chain = super::reach_chain("fishing", 1, 40, &mut counter, &mut after, &crate::work_rate::prior_rate);
    let methods: Vec<(u8, String)> = chain
        .iter()
        .map(|node| match &node.kind {
            NodeKind::ReachLevel { level, .. } => (*level, node.alternatives[0].method.clone()),
            other => panic!("reach nodes only, got {other:?}"),
        })
        .collect();
    let expected: Vec<(u8, String)> = [
        (5, "raw_shrimp"),
        (10, "raw_sardine"),
        (20, "raw_sardine"),
        (25, "raw_trout"),
        (35, "raw_pike"),
        (40, "raw_salmon"),
    ]
    .iter()
    .map(|(level, fish)| (*level, format!("gather:fishing/{fish}")))
    .collect();
    assert_eq!(methods, expected);
    let mut counter = 0;
    let mut after = String::new();
    let mining = super::reach_chain("mining", 12, 20, &mut counter, &mut after, &crate::work_rate::prior_rate);
    assert_eq!(mining[0].alternatives[0].method, "gather:mining/copper_ore", "12→15 mines copper, iron needs 15");
    assert_eq!(mining[1].alternatives[0].method, "gather:mining/iron_ore", "15→20 mines iron");
}

/// PRD3 D-A: a producible object never gets an NPC shop leg (bronze
/// sword: smithed; air runes: runecrafted); a non-producible one keeps
/// it (shears, nature runes are not sold in F2P shops at all).
#[test]
fn merchant_legs_follow_the_keepers() {
    // User 2026-11-15: a stocked object has a shop leg, producible or not.
    let nodes = expand_goal(&GoalKind::Obtain { item: "bronze_sword".to_string(), count: 1 }, &profile());
    assert!(nodes[0].alternatives.iter().any(|alt| alt.method == "shop:buy"), "bronze_sword: a keeper stocks it, got {:?}", nodes[0].alternatives);
    let nature = expand_goal(&GoalKind::Obtain { item: "naturerune".to_string(), count: 1 }, &profile());
    assert!(!nature[0].alternatives.iter().any(|alt| alt.method == "shop:buy"), "no F2P keeper stocks nature runes");
    let shears = expand_goal(&GoalKind::Obtain { item: "shears".to_string(), count: 1 }, &profile());
    assert!(shears[0].alternatives.iter().any(|alt| alt.method == "shop:buy"), "shears stay buyable");
    // The tool gate counts held gear only, merchant goods included (the
    // obtain leg buys them before the launch).
    let mut ctx = ReadyCtx::blind(0.5);
    ctx.coins = 1000;
    assert!(!super::gear_ok("bronze_axe", &ctx), "bronze axe is smithed: no merchant funding");
    assert!(!super::gear_ok("net", &ctx), "a fundable net is not a held net");
    ctx.tools = vec!["net".to_string()];
    assert!(super::gear_ok("net", &ctx));
}

/// Live bct5rxpg (2026-11-12): shrimp fishing needs combat 15 (Draynor
/// wizards), so the site pick fell back to `market:buy` the resolver had
/// refused for want of coins. The fallback only ever tries field
/// methods; with none safe, the node blocks on the coins of the purchase
/// the market offers (2026-11-14, ryan_mason: never on the combat level
/// when a purchase sells the object, `prefer_purchase_over_combat`).
#[test]
fn site_fallback_never_revives_a_refused_purchase() {
    use crate::model::NodeStatus;
    let mut nodes = expand_goal(&GoalKind::Obtain { item: "raw_shrimp".to_string(), count: 1 }, &profile());
    let mut ctx = ReadyCtx::blind(0.5);
    ctx.coins = 0;
    ctx.combat = 3;
    ctx.tools = vec!["net".to_string()];
    ctx.position = Some((3222, 3218, 0));
    resolve_ready(&mut nodes[0], &ctx);
    assert_ne!(nodes[0].method.as_deref(), Some("market:buy"), "no coins: never a purchase, got {:?}", nodes[0].status);
    assert_ne!(nodes[0].method.as_deref(), Some("market:bid"), "the bid marker is no method");
    assert!(matches!(&nodes[0].status, NodeStatus::Blocked { reason } if reason.starts_with("missing:coins:")), "got {:?}", nodes[0].status);
}

/// 2026-11-13: an object the bot cannot make (no workable production)
/// with a covered ask is a pure buy: the brain places it and waits. Tour
/// 3 point 2: the net now has a ground spawn in route reach (Wilderness,
/// 213 tiles from Edgeville): the harpoon (F2P shop only) is the case.
#[test]
fn unmakeable_covered_ask_is_a_pure_buy() {
    let mut nodes = expand_goal(&GoalKind::Obtain { item: "harpoon".to_string(), count: 1 }, &profile());
    let mut ctx = ReadyCtx::blind(0.72);
    ctx.coins = 500;
    ctx.price = 5;
    ctx.best_ask = Some(5);
    resolve_ready(&mut nodes[0], &ctx);
    assert_eq!(nodes[0].method.as_deref(), Some("market:buy"), "{:?}", nodes[0].alternatives);
}

/// Live 2026-11-13: 40 % of melee climb ticks replayed tranches already
/// held (every goal expanded from level 1). A goal climbs from the live
/// level: attack 55 at live attack 45 is one tranche 45 -> 55, worked
/// with the tier open at 45.
#[test]
fn goals_climb_from_the_live_level() {
    let live = |skill: &str| if skill == "attack" { 45 } else { 1 };
    let goal = GoalKind::MaxSkills { skills: vec!["attack".to_string()], level: 55 };
    let nodes = super::expand_goal_from(&goal, &profile(), &live);
    assert_eq!(nodes.len(), 1, "one tranche 45 -> 55, got {nodes:?}");
    assert!(matches!(&nodes[0].kind, NodeKind::ReachLevel { skill, level: 55 } if skill == "attack"));
    assert_eq!(nodes[0].alternatives[0].method, reach_method("attack", 45), "the tier open at the live level");
    assert!(nodes[0].deps.is_empty());
    let held = super::expand_goal_from(&GoalKind::MaxSkills { skills: vec!["attack".to_string()], level: 40 }, &profile(), &live);
    assert!(held.is_empty(), "a level already held expands to nothing, got {held:?}");
    let fresh = super::expand_goal_from(&goal, &profile(), &|_| 1);
    assert_eq!(fresh.len(), expand_goal(&goal, &profile()).len(), "unknown levels (1) keep the full ladder");
    let guild = super::expand_goal_from(&GoalKind::AccessArea { area: "cooks_guild".to_string() }, &profile(), &|skill| if skill == "cooking" { 40 } else { 1 });
    assert!(
        guild.iter().all(|node| !matches!(&node.kind, NodeKind::ReachLevel { level, .. } if *level <= 40)),
        "guild gates climb from the live level too, got {guild:?}"
    );
}

/// A priced tranche (`training`) locks the brain's pick: its batch rides
/// on the node; the hammer it lacks and the bars the pick found short
/// block at once (`missing:hammer,bronze_bar`), the pick's method kept to
/// size the obtains. Without a pick the static tranche method resolves.
#[test]
fn a_training_pick_locks_or_blocks_on_all_it_lacks() {
    use crate::model::{Alternative, NodeStatus};
    let mut ctx = ReadyCtx::blind(0.5);
    let pick = crate::training::TrainPick { method: "smith:bronze_platebody".to_string(), batch: 0, missing: vec!["bronze_bar".to_string()], buys_inputs: false, cost_per_xp: 1.0, xp_per_tick: 3.9, profit_per_tick: -1.0 };
    ctx.training = Some(pick.clone());
    let mut node = Node::new("n3", NodeKind::ReachLevel { skill: "smithing".to_string(), level: 20 }, Vec::new(), 20);
    node.alternatives.push(crate::model::Alternative { method: reach_method("smithing", 18), est_ticks: 0, est_coins: 0 });
    node.status = NodeStatus::Ready;
    resolve_ready(&mut node, &ctx);
    assert_eq!(node.method.as_deref(), Some("smith:bronze_platebody"));
    assert_eq!(node.status, NodeStatus::Blocked { reason: "missing:hammer,bronze_bar".to_string() });
    assert_eq!(crate::replan::need_count_from(&node, "bronze_bar", Some(18)), crate::sizing::tranche_need("smith:bronze_platebody", 18, 20, "bronze_bar").expect("bars"));
    let mut alch = Node::new("n4", NodeKind::ReachLevel { skill: "magic".to_string(), level: 35 }, Vec::new(), 35);
    alch.status = NodeStatus::Ready;
    ctx.tools = vec!["hammer".to_string(), "naturerune".to_string(), "firerune".to_string()];
    ctx.training = Some(crate::training::TrainPick { method: "alch:iron_dagger".to_string(), batch: 120, missing: vec!["naturerune".to_string()], buys_inputs: false, cost_per_xp: 2.0, xp_per_tick: 6.0, profit_per_tick: -2.0 });
    resolve_ready(&mut alch, &ctx);
    assert_eq!(alch.batch, 120);
    assert_eq!(alch.status, NodeStatus::Blocked { reason: "missing:naturerune".to_string() });
    assert_eq!(crate::replan::need_count_from(&alch, "naturerune", Some(25)), 120, "the batch, not the whole climb");
    ctx.training = None;
    node.status = NodeStatus::Ready;
    node.method = None;
    resolve_ready(&mut node, &ctx);
    assert_eq!(node.method.as_deref(), Some("smith:iron_dagger"), "static tranche method");
    assert_eq!(node.batch, 0);
}

/// No price floor on a bid (user 2026-11-18: "retire les floor de
/// prix"): a `market:buy` the wallet covers rests at whatever it can pay,
/// a 10-coin rune axe as much as a 1-coin feather; the sellers decide.
#[test]
fn a_low_bid_is_still_an_offer() {
    let mut nodes = expand_goal(&GoalKind::Obtain { item: "rune_axe".to_string(), count: 1 }, &profile());
    let mut ctx = ReadyCtx::blind(0.5);
    ctx.coins = 10;
    ctx.price = 1;
    ctx.levels = vec![("smithing".to_string(), 1)];
    resolve_ready(&mut nodes[0], &ctx);
    assert_eq!(nodes[0].method.as_deref(), Some("market:buy"), "a 10-coin bid is an offer: {:?}", nodes[0].alternatives);
}

/// R3.3: a reach tranche carries its duration from its method's yield,
/// level by level (`sizing::tranche_ticks`), never a fixed window: the
/// shrimp tranche 1->5 and the sardine one 5->10 each their own.
#[test]
fn reach_tranches_carry_their_yield_duration() {
    let nodes = expand_goal(&GoalKind::MaxSkills { skills: vec!["fishing".to_string()], level: 10 }, &profile());
    let mut start = 1;
    for node in nodes.iter().filter(|node| matches!(node.kind, NodeKind::ReachLevel { .. })) {
        let NodeKind::ReachLevel { level, .. } = node.kind else { continue };
        let alt = node.alternatives.first().expect("a tranche method");
        let expected = crate::sizing::tranche_ticks(&alt.method, start, level).expect("fishing rate").ceil() as u64;
        assert_eq!(alt.est_ticks, expected, "{} {start}->{level}", alt.method);
        assert!(alt.est_ticks > 0);
        start = level;
    }
}

/// R7 suite (2026-11-17): a `reach_combat` node reads its fight on the
/// training guide like any climb (the measured lines), never the static
/// chickens alone: the brain's pick locks it; without a pick the static
/// training method still resolves.
#[test]
fn a_combat_level_climb_locks_the_guides_pick() {
    use crate::model::{Alternative, NodeStatus};
    let mut ctx = ReadyCtx::blind(0.5);
    ctx.combat = 40;
    ctx.training = Some(crate::training::TrainPick { method: "fight:melee/cows".to_string(), batch: 0, missing: Vec::new(), buys_inputs: false, cost_per_xp: 0.0, xp_per_tick: 1.0, profit_per_tick: 0.1 });
    let mut node = Node::new("n7", NodeKind::ReachCombat { level: 45 }, Vec::new(), 45);
    node.alternatives.push(crate::model::Alternative { method: "fight:melee/chickens".to_string(), est_ticks: 0, est_coins: 0 });
    node.status = NodeStatus::Ready;
    resolve_ready(&mut node, &ctx);
    assert_eq!(node.method.as_deref(), Some("fight:melee/cows"), "{:?}", node.status);
    ctx.training = None;
    node.method = None;
    node.status = NodeStatus::Ready;
    resolve_ready(&mut node, &ctx);
    assert_eq!(node.method.as_deref(), Some("fight:melee/chickens"), "the static training without a pick");
}

/// Live 2026-11-18: the keeper is the cheapest seller of uncut sapphires
/// (25 coins) but the two gem shops sell 2 in a window; a bot needing 70
/// never takes the keeper first (31 bots bounced between the empty
/// shops), it buys the resting asks. A need the window covers still
/// takes the keeper.
#[test]
fn a_keeper_short_of_the_need_is_not_the_first_seller() {
    let mut nodes = expand_goal(&GoalKind::Obtain { item: "uncut_sapphire".to_string(), count: 70 }, &profile());
    let mut ctx = ReadyCtx::blind(0.72);
    ctx.coins_per_tick = 2.0;
    ctx.price = 450;
    ctx.shop_price = 25;
    ctx.coins = 100000;
    ctx.best_ask = Some(420);
    ctx.shop_window_units = Some(2);
    let mut short = nodes[0].clone();
    resolve_ready(&mut short, &ctx);
    assert_ne!(short.method.as_deref(), Some("shop:buy"), "2 units a window for a need of 70: {:?}", short.alternatives);
    // No ask at all (the fallback merchant, rule 3): still not the
    // keeper, a bid. The Edgeville dungeon hill giants drop sapphires
    // (a drop farm since user 2026-11-21): production with a standing
    // bid beside it (D-B, rule 2) rather than a resting bid alone.
    let mut no_ask = ctx.clone();
    no_ask.best_ask = None;
    let mut bare = nodes[0].clone();
    resolve_ready(&mut bare, &no_ask);
    assert_ne!(bare.method.as_deref(), Some("shop:buy"), "no seller, a short keeper: {:?}", bare.alternatives);
    assert_eq!(bare.method.as_deref(), Some("farm:uncut_sapphire"), "the hill giants' drop farm: {:?}", bare.alternatives);
    assert!(bare.alternatives.iter().any(|alt| alt.method == "market:bid"), "a standing bid beside it: {:?}", bare.alternatives);
    let mut covered = ctx.clone();
    covered.shop_window_units = Some(100);
    resolve_ready(&mut nodes[0], &covered);
    assert_eq!(nodes[0].method.as_deref(), Some("shop:buy"), "the window covers the need: the keeper");
}

/// Live 2026-11-25 (126 stuck goals on 51 bots): `market order for 309
/// airrune unfilled after 6000 ticks`, thrice, the keeper (Aubury) selling
/// the rune all along; its window short of the need kept the market leg
/// and its resting bid. Once the market leg went unfilled, the keeper
/// that sells the object is the way, window or not.
#[test]
fn an_unfilled_market_leg_falls_back_to_the_keeper() {
    let nodes = expand_goal(&GoalKind::Obtain { item: "uncut_sapphire".to_string(), count: 70 }, &profile());
    let mut ctx = ReadyCtx::blind(0.72);
    ctx.coins_per_tick = 2.0;
    ctx.price = 450;
    ctx.shop_price = 25;
    ctx.coins = 100000;
    ctx.best_ask = None;
    ctx.shop_window_units = Some(2);
    // The market's chance: a resting bid, no keeper (window short).
    let mut fresh = nodes[0].clone();
    resolve_ready(&mut fresh, &ctx);
    assert_ne!(fresh.method.as_deref(), Some("shop:buy"), "{:?}", fresh.alternatives);
    // The same node after its market leg rested unfilled: the keeper.
    let mut spent = nodes[0].clone();
    spent.last_error = crate::market_unfilled_error(70, "uncut_sapphire", 6000, 0, 0);
    resolve_ready(&mut spent, &ctx);
    assert_eq!(spent.method.as_deref(), Some("shop:buy"), "{:?}", spent.alternatives);
    // With an ask the wallet covers too: the market had its chance.
    let mut asked = ctx.clone();
    asked.best_ask = Some(30);
    let mut again = nodes[0].clone();
    again.last_error = crate::market_unfilled_error(70, "uncut_sapphire", 6000, 0, 0);
    resolve_ready(&mut again, &asked);
    assert_eq!(again.method.as_deref(), Some("shop:buy"), "{:?}", again.alternatives);
    // A wallet short of the keeper's price never re-bids: the drop farm.
    let mut poor = ctx.clone();
    poor.coins = 500;
    let mut broke = nodes[0].clone();
    broke.last_error = crate::market_unfilled_error(70, "uncut_sapphire", 6000, 0, 0);
    resolve_ready(&mut broke, &poor);
    assert_eq!(broke.method.as_deref(), Some("farm:uncut_sapphire"), "{:?} {:?}", broke.status, broke.alternatives);
}

/// Live 2026-11-23, david_clay: 100 uncut diamonds, 1.44M free coins,
/// ask 632. The drop farm was picked beside the bid, no site was safe at
/// the bot's combat level, and `prefer_purchase_over_combat` filed
/// `missing:coins:63200` although the wallet paid it: the resolve looped
/// every 3 s on a `have_coins` already met. A covered purchase is the
/// method, never a coin block.
#[test]
fn a_covered_purchase_replaces_an_unsafe_farm() {
    use crate::model::NodeStatus;
    let mut nodes = expand_goal(&GoalKind::Obtain { item: "uncut_diamond".to_string(), count: 100 }, &profile());
    let mut ctx = ReadyCtx::blind(0.5);
    ctx.coins = 1_443_264;
    ctx.price = 632;
    ctx.best_ask = Some(632);
    ctx.combat = 3;
    ctx.position = Some((3222, 3218, 0));
    resolve_ready(&mut nodes[0], &ctx);
    assert!(!matches!(&nodes[0].status, NodeStatus::Blocked { .. }), "got {:?} {:?}", nodes[0].status, nodes[0].alternatives);
    assert_eq!(nodes[0].method.as_deref(), Some("market:buy"));
}

/// Live 2026-11-25 (ryan_park, hana_91, arthur_hart): `bid 127/127
/// chaosrune @ 1045` on the market while Aubury sells it at 15. A market
/// profile's input node lists `market:buy` alone (`replan::buys_by_market`)
/// and the keeper was never weighed. The resolve now sees the keeper that
/// sells the object, and takes it when the ask is above its price.
#[test]
fn a_market_only_input_buys_at_the_keeper_when_the_ask_is_above_its_price() {
    let buy_only = |count: i64| {
        let mut node = Node::new("n9", NodeKind::ObtainItems { item: "chaosrune".to_string(), count }, Vec::new(), count);
        node.alternatives.push(crate::model::Alternative { method: "market:buy".to_string(), est_ticks: 0, est_coins: 0 });
        node
    };
    let mut ctx = ReadyCtx::blind(0.41);
    ctx.coins_per_tick = 2.0;
    ctx.price = 1045;
    ctx.shop_price = 15;
    ctx.coins = 500_000;
    ctx.best_ask = Some(1045);
    ctx.shop_window_units = Some(1000);
    let mut node = buy_only(127);
    resolve_ready(&mut node, &ctx);
    assert_eq!(node.method.as_deref(), Some("shop:buy"), "{:?}", node.alternatives);
    assert!(node.alternatives.iter().any(|alt| alt.method == "market:buy"), "the market stays a leg: {:?}", node.alternatives);
    // No ask at all: the keeper too (the window covers).
    let mut bare = ctx.clone();
    bare.best_ask = None;
    let mut none = buy_only(127);
    resolve_ready(&mut none, &bare);
    assert_eq!(none.method.as_deref(), Some("shop:buy"), "{:?}", none.alternatives);
    // An ask under the keeper's price stays on the market: supply and
    // demand, no cap either way.
    let mut cheap = ctx.clone();
    cheap.best_ask = Some(9);
    let mut below = buy_only(127);
    resolve_ready(&mut below, &cheap);
    assert_eq!(below.method.as_deref(), Some("market:buy"), "{:?}", below.alternatives);
    // The keeper sold none on the last trip: the market takes it.
    let mut drained = buy_only(127);
    drained.last_error = "shopbuy chaosrune: shop runeshop sold none at (3253, 3401, 0)".to_string();
    resolve_ready(&mut drained, &ctx);
    assert_eq!(drained.method.as_deref(), Some("market:buy"), "{:?}", drained.alternatives);
    // It sold only part (a partial buy) and no ask rests: still the market
    // (a resting bid), never a second trip to the drained keeper.
    let mut part = buy_only(127);
    part.last_error = crate::bans_scope::shop_part_error("chaosrune");
    resolve_ready(&mut part, &bare);
    assert_eq!(part.method.as_deref(), Some("market:buy"), "{:?}", part.alternatives);
    // A keeper site cooled after a `contended` block: the market too, not
    // the next shop (user 2026-11-25).
    let mut cooled_ctx = ctx.clone();
    cooled_ctx.cooled = lifescape_gamedata::obtain::ways("chaosrune")
        .into_iter()
        .filter(|way| way.kind == lifescape_gamedata::obtain::WayKind::Shop)
        .flat_map(|way| way.sites)
        .map(|site| crate::cooldown::cool_key("shop:buy", Some(site)))
        .take(1)
        .collect();
    assert!(!cooled_ctx.cooled.is_empty());
    let mut contended = buy_only(127);
    resolve_ready(&mut contended, &cooled_ctx);
    assert_eq!(contended.method.as_deref(), Some("market:buy"), "{:?}", contended.alternatives);
    cooled_ctx.best_ask = None;
    let mut bid = buy_only(127);
    resolve_ready(&mut bid, &cooled_ctx);
    assert_eq!(bid.method.as_deref(), Some("market:buy"), "no ask: a resting bid, not the next keeper: {:?}", bid.alternatives);
}

/// A window short of the need sells its part first when the part saves
/// more than the trip costs (the market takes the rest on the next
/// resolve); a window whose part saves less than the trip stays on the
/// market (the two sapphires of the gem shops).
#[test]
fn a_partial_window_sells_its_part_when_it_pays_the_trip() {
    let mut ctx = ReadyCtx::blind(0.41);
    ctx.coins_per_tick = 2.0;
    ctx.price = 1045;
    ctx.shop_price = 15;
    ctx.coins = 500_000;
    ctx.best_ask = Some(1045);
    let decide = |ctx: &ReadyCtx| {
        let mut node = Node::new("n9", NodeKind::ObtainItems { item: "chaosrune".to_string(), count: 127 }, Vec::new(), 127);
        node.alternatives.push(crate::model::Alternative { method: "market:buy".to_string(), est_ticks: 0, est_coins: 0 });
        resolve_ready(&mut node, ctx);
        node.method.clone().unwrap_or_default()
    };
    let mut part = ctx.clone();
    part.shop_window_units = Some(40);
    assert_eq!(decide(&part), "shop:buy", "40 of 127 at 1030 coins less each pays the trip");
    let mut crumb = ctx.clone();
    crumb.shop_window_units = Some(1);
    assert_eq!(decide(&crumb), "market:buy", "one unit saves less than the trip costs");
}

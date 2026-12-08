//! Long-term planner (lot cerveau): HTN goal expansion, tick costs,
//! engagement and replanning. Pure: caller-supplied numbers in, node
//! decisions out. No network, no files, no cross-bot state (D22): market
//! prices, trends and published yields arrive as plain arguments from the
//! brain, which reads only public market data.

#![forbid(unsafe_code)]

pub mod activity;
pub mod alcher;
pub mod alt_site;
pub mod ambition;
pub mod input_margin;
pub mod ambition_catalog;
pub mod ambition_fleet;
pub mod ambition_ladder;
pub mod ambition_review;
pub mod ambition_supply;
pub mod ambition_value;
pub mod chain_coverage;
pub mod bans;
pub mod alchemy;
pub mod investment;
pub mod bid_reach;
pub mod bid_release;
pub mod ambition_reserve;
pub mod bid_trade;
pub mod bid_response;
pub mod bid_npc;
pub mod scan_memo;
pub mod bans_scope;
pub mod catalog;
pub mod chains;
pub mod combat;
pub mod cooldown;
pub mod cost;
pub mod dialogue_site;
pub mod equip_wait;
pub mod equip_buy_wait;
pub mod expand;
pub mod food_gate;
pub mod gear_budget;
pub mod gear_choice;
pub mod gear_keep;
pub mod gear_ladder;
pub mod gear_plan;
pub mod gear_smith;
pub mod gear_target;
pub mod gear_weapon;
pub mod guide_chain;
pub mod guide_chain_row;
pub mod guide_cost;
pub mod guide_engine;
pub mod guide_feasible;
pub mod guide_flows;
pub mod guide_methods;
pub mod guide_model;
pub mod guide_money;
pub mod guide_pick;
pub mod guide_prereq;
pub mod guide_read;
pub mod guide_share;
pub mod guide_training;
pub mod goals;
pub mod launch_apply;
pub mod launch_decide;
pub mod launch_inputs;
pub mod launch_leaf;
pub mod launch_note;
pub mod upkeep;
pub mod upkeep_ambition;
pub mod upkeep_graph;
pub mod upkeep_role;
pub mod lifecycle;
pub mod lifecycle_cycle;
pub mod climb_release;
pub use climb_release::{below_chain, climb_above, release_climb};
pub mod lifecycle_retire;
pub mod lifecycle_stale;
pub use lifecycle_stale::abandon_stale_goal_work;
pub mod life_memory;
pub mod market_fit;
pub mod market_maker;
pub mod market_value;
pub mod merchant_arbitrage;
pub mod derived_demand;
pub mod mapping;
pub mod method_way;
pub mod superheat_gate;
pub mod spawn_share;
pub mod method_rate;
pub mod method_rate_fight;
pub mod method_rate_trip;
pub mod method_rate_units;
pub mod unit_xp;
pub mod spell_methods;
pub mod model;
pub mod money_pick;
pub mod obtain_legs;
pub mod plan_read;
pub mod profit;
pub mod quest_hold;
pub mod quests;
pub mod rare_items;
pub mod replan;
pub mod resolve_obtain;
pub mod shop_drain;
pub mod shop_site;
pub mod serve_value;
pub mod side_goal;
pub mod need_withdraw;
pub mod session_resize;
pub mod skeleton_deps;
pub mod sizing;
pub mod stock_lot;
pub mod stock_target;
pub mod space;
pub mod tool_kit;
pub mod tool_upgrade;
pub mod tools;
pub mod trade_craft;
pub mod training;
pub mod training_production;
pub mod training_spells;
pub mod tranches;
pub mod spend_goal;
pub mod overall_goal;
pub mod train_score;
pub mod work_rate;

pub use catalog::{
    activity_from_value, activity_to_value, catalog_from_value, catalog_to_value, validate, Activity, Arch,
    Epoch, Prereqs, Stack,
};
pub use chains::{
    best_for_money, best_for_xp, boot_covers, boot_plan, chain_by_id, cheapest_source, eval_chain, eval_chain_with, quest_shortcut,
    quests_for_goal, synergies, usable_chains, xp_per_tick, BootStep, Chain, ChainEval, ChainPrices, ChainStep,
    QuestShortcut, Source, SourceCtx, CHAINS, WILDERNESS_TAX_TICKS,
};
pub use combat::{combat_level, fight_style, goal_combat_style, min_combat_for_method, pick_site, pick_site_gated, pick_site_paid, training_method, BaseLevels, CombatError, Fare, Pass, SitePick};
pub use cost::{choose_market_or_farm, cost_craft, cost_farm, cost_market_buy, rank_money_method};
pub use expand::{expand_goal, expand_goal_from, method_feasible, required_tool, resolve_ready};
pub use lifecycle_retire::{retire_due, retire_finished, Retirement};
pub use life_memory::{LifeMemory, Retired, RECENT_CAP};
pub use lifecycle::{abandon_for_role, abandon_goal_work, max_id_number, complete_node, end_engagement, graph_state, insert_gear_step, insert_ready, park_for_fill, withdraw_gear_step, mark_launched, reached_live, next_id, normalize, record_block, record_block_from, record_block_with, record_wait_block, record_contract_error, retry_uncounted, wait_open, record_failure, record_failure_timed, record_made, record_progress, record_xp, retarget_market, retarget_produce, revive_stuck, FailureFold, GraphState, MAX_BLOCKS, MAX_FAILURES, MAX_REVIVES, REVIVE_COOLDOWN_TICKS};
pub use bans_scope::{banned_scope, market_failed, market_shortfall, market_route, market_unfilled_error, rescue_candidates, rescued_before, MARKET_RESCUE_TAG, PRODUCE_RESCUE_TAG};
pub use bans::{supply_lifted_bans, ban_entry, ban_states, banned_skills, quest_lifted_bans, stuck_cause, unban_entry, BanState, StuckCause, SKILL_BAN_TICKS, UNBAN_TAG};
pub use gear_ladder::{gear_move, next_gear_step, next_ready, next_ready_except, withdraw_dead_steps, withdraw_melee_set, GearMove, GearStep, GEAR_SHARE_PCT, TOOL_SHARE_PCT};
pub use profit::{chain_profit, ChainProfit, ProfitError};
pub use quests::{method_quest, missing_quest, quests_done_from, quests_done_in_graph};
pub use quest_hold::{cooled_quest_nodes, cooled_quests, node_quest, open_quests, quest_ban_key, quest_shortfalls, reserved_quest_objects, withhold_reserved, QuestShortfall, QUEST_BAN_PREFIX};
pub use side_goal::{goal_feasible, method_banned, pays_its_way, side_goal, side_goal_with, steer_for_work, steer_off_bans, WorkSteer, SIDE_PREFIX};
pub use goals::{append_goal, append_goal_with, draw_goal, draw_goal_origin, draw_goal_origin_held, draw_goal_origin_with, goal_closed, goal_root_done, goal_skills, lowest_skill_goal, serves_goal, next_goal, NoGoal, DONE_TAG, OVERALL_SKILLS, STUCK_TAG, TRAINABLE};
pub use ambition::{
    achieved, ambition_from_value, describe as describe_ambition, ambition_to_value, drop_stale_products, extend as extend_ambition, goal_for_milestone, mark_drawn, may_change, new_ambition,
    new_ambition_extended, new_ambition_extended_supplied, new_ambition_supplied, refresh_supplied, next_milestone, open_count, resume_set_aside, set_aside, drawable, pinned, pinned_ambition, release_pin, AmbitionError, BotNow, Pin,
    on_goal_closed, on_goal_shortfall, refresh, revise, Ambition, CloseOutcome, Milestone, MilestoneStatus, Revision, Stamp, Target,
    milestone_cool_key, AMBITION_CHANGE_TICKS, ALCHER, GENERALIST, MILESTONE_MAX_BLOCKS, MILESTONE_SHORTFALL_COOL_TICKS, OVERALL,
};
pub use ambition_catalog::{kind_weights, DemandItem, KindDemand, GROUPS};
pub use market_maker::{become_quoting, maker_post, maker_role, quoting, switch_due, MakerPhase, MakerRole, MAKER_POSTS, MAKE_METHOD, MAKERS_ACTIVE, MAKER_RETIRED_CAUSE, MARKET_MAKER_KIND, MAKER_ROLE_CAUSE};
pub use ambition_review::{adopt_need_mark, redraw_gaps, OPERATOR_RULE, draw_rule_for, goal_from_earlier_ambition, is_milestone_origin, keeps_ladder_end, mark_rule, needs_review, review_slot_ticks, LEVEL_RULE, NEED_RULE, REVIEW_SPREAD_TICKS, STALE_GOAL_CAUSE};
pub use ambition_fleet::{assign_fleet, coverage_gaps, draw_kind, level_led, neediest_kind, saturate, Assignment, FleetBot, LEVEL_LED_ACCOUNTS, PROTECTED_WHY};
pub use ambition_value::{assign_by_value, kind_value, pick_by_value, protected, rebalance, KindValue, Pick, Reassignment, UnservedBid, ValueContext, ASKED_SHARE, PROTECTED_ACCOUNTS};
pub use launch_inputs::{base_of, entry_is as live_entry_is, free_count, free_tool_names, live_units, locked_in, read_stacks, LaunchInputs, LiveStack};
pub use mapping::map_method;
pub use model::{
    Alternative, Archetype, Engagement, GoalKind, HistoryEntry, Life, Node, NodeKind, NodeStatus,
    Profile, life_from_value, life_to_value,
};
pub use replan::{need_count, ReplanCause, draw_engagement_ticks, needs_replan, replan_node, INPUT_BATCH};
pub use space::{
    Fallback, ItemEcon, cleanup_cooling, cleanup_needed, cleanup_stalled, janitor_stalled, d17_order, fallback_for, iron_may_use, launch_allowed,
    market_leg, needs_cleanup, reserve_floor, triage_bank, BANK_TYPE_LIMIT, CLEANUP_RETRY_SECS, CLEANUP_SHORT_TAG, FOOD_KEEP_MIN,
};
pub use alcher::{become_alcher, is_alcher, role_lifted_bans, ALCHER_ROLE_CAUSE, OPERATOR_ROLE_CAUSE};

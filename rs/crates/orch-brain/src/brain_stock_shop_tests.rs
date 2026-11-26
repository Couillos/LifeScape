use super::*;
use lifescape_planner::{Archetype, GoalKind, Profile};

#[test]
fn a_shop_sold_object_goes_to_the_shop_first_the_rest_to_the_market() {
    assert_eq!(decide(true, false, false), Route::Shop);
    assert_eq!(decide(true, true, false), Route::Wait, "an open obtain: no bid beside it");
    assert_eq!(decide(true, false, true), Route::Market, "shop tried lately: the remainder bids");
    assert_eq!(decide(false, false, false), Route::Market, "no keeper: the market");
    assert_eq!(decide(false, true, false), Route::Market);
}

#[test]
fn routing_reads_the_shop_and_the_cooldown_and_filing_cools_down() {
    let none: Vec<String> = Vec::new();
    assert_eq!(route("t_shop", "earthrune", &none, 0.0), Route::Shop, "Aubury sells earth runes");
    assert_eq!(route("t_shop", "earthrune", &["earthrune".to_string()], 0.0), Route::Wait);
    assert_eq!(route("t_shop", "dragon_bones_zz", &none, 0.0), Route::Market);
    let mut life = Life {
        schema: 1,
        account: "t_shop".to_string(),
        created_at: 0,
        seed: 1,
        profile: Profile::new(false, 1.0, 0.5, 1, Archetype::Producer),
        goal: GoalKind::MaxSkills { skills: vec!["fishing".to_string()], level: 40 },
        nodes: Vec::new(),
        engagement: None,
        active: None,
        history: Vec::new(),
        ambition: None,
        goal_origin: None,
        memory: Default::default(),
    };
    let legs = vec![ShopLeg { item: "earthrune".to_string(), qty: 120 }];
    assert!(file("t_shop", &mut life, &legs, 10.0));
    assert_eq!(life.nodes.len(), 1);
    assert!(life.nodes[0].deps.is_empty(), "never a prerequisite");
    assert_eq!(life.nodes[0].alternatives.iter().map(|alt| alt.method.as_str()).collect::<Vec<_>>(), ["shop:buy", "market:buy"]);
    assert_eq!(route("t_shop", "earthrune", &none, 20.0), Route::Market, "cooling");
    assert_eq!(route("t_shop", "earthrune", &none, 10.0 + RETRY_SECS + 1.0), Route::Shop);
}

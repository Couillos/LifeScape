//! The Smithing gate of a superheat method. `superheat:<bar>` casts
//! Superheat Item (Magic 43) AND smelts the bar: the bot also needs the
//! Smithing level of `smelt:<bar>` (live 2026-11-25, sean_lane smithing
//! < 70: `superheat:adamantite_bar` failed 8 times, "You need a smithing
//! level of at least 70 to smelt Adamantite"). The levels are the smelt
//! method's own (`method_way`), no table of ours.

use crate::expand::ReadyCtx;

/// The (skill, level) the smelt of a `superheat:<bar>` method adds beside
/// Magic; `None` for any other method.
pub fn smelt_gate(method: &str) -> Option<(String, i64)> {
    let bar = method.strip_prefix("superheat:")?;
    let (_, way) = crate::method_way::method_way(&format!("smelt:{bar}"))?;
    way.skill
}

/// The smelt gate of `method` when the bot's live level is below it.
pub fn gate_gap(method: &str, ctx: &ReadyCtx) -> Option<(String, i64)> {
    let (skill, needed) = smelt_gate(method)?;
    let have = ctx.levels.iter().find(|(name, _)| *name == skill).map(|(_, level)| i64::from(*level))?;
    (have < needed).then_some((skill, needed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn superheat_needs_the_smelt_smithing_level() {
        assert_eq!(smelt_gate("superheat:adamantite_bar"), Some(("smithing".to_string(), 70)));
        assert_eq!(smelt_gate("superheat:iron_bar"), Some(("smithing".to_string(), 15)));
        assert_eq!(smelt_gate("smelt:iron_bar"), None);
        let mut ctx = ReadyCtx::blind(0.5);
        ctx.levels = vec![("smithing".to_string(), 69), ("magic".to_string(), 60)];
        assert_eq!(gate_gap("superheat:adamantite_bar", &ctx), Some(("smithing".to_string(), 70)));
        assert!(!crate::tools::method_feasible("superheat:adamantite_bar", &ctx));
        ctx.levels = vec![("smithing".to_string(), 70)];
        assert_eq!(gate_gap("superheat:adamantite_bar", &ctx), None);
    }

    /// The resolver blocks on the missing smithing level instead of
    /// picking the superheat leg.
    #[test]
    fn produce_never_resolves_superheat_below_the_smelt_level() {
        let mut ctx = ReadyCtx::blind(0.5);
        ctx.levels = vec![("smithing".to_string(), 50), ("magic".to_string(), 60)];
        let mut node = crate::model::Node::new("n1", crate::model::NodeKind::ObtainItems { item: "adamantite_bar".to_string(), count: 100 }, Vec::new(), 1);
        node.alternatives = crate::obtain_legs::produce_alternatives("adamantite_bar");
        crate::resolve_obtain::resolve_obtain(&mut node, "adamantite_bar", 100, &ctx);
        assert_ne!(node.method.as_deref(), Some("superheat:adamantite_bar"), "{:?}", node.status);
    }
}

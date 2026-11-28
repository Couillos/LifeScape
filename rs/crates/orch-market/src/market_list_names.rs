#![forbid(unsafe_code)]
//! Names of the market list's rows (live 2026-11-28: the 14 capes share the
//! display "Cape", so a list grouped by display name hid every cape but the
//! first, and its buy orders with it). The list groups by object; this
//! module names the groups.

use std::collections::HashMap;

/// "blue_cape" -> "Blue cape".
pub fn humanize(internal: &str) -> String {
    let spaced = internal.replace('_', " ");
    let mut chars = spaced.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// Shown name of each group, in input order. `groups` are
/// `(object id, display name)`. A unique display name stays as is; groups
/// sharing one take their object's humanized internal name, or the display
/// name followed by the id (`Cape (1021)`) when that would still collide
/// or the internal name is missing.
pub fn shown_names(groups: &[(i64, String)], internal: impl Fn(i64) -> Option<String>) -> Vec<String> {
    let mut by_display: HashMap<&str, usize> = HashMap::new();
    for (_, display) in groups {
        *by_display.entry(display.as_str()).or_insert(0) += 1;
    }
    let candidates: Vec<String> = groups
        .iter()
        .map(|(id, display)| {
            if by_display[display.as_str()] < 2 {
                return display.clone();
            }
            match internal(*id).filter(|name| !name.is_empty()) {
                Some(name) => humanize(&name),
                None => format!("{display} ({id})"),
            }
        })
        .collect();
    let mut seen: HashMap<&str, usize> = HashMap::new();
    for name in &candidates {
        *seen.entry(name.as_str()).or_insert(0) += 1;
    }
    groups
        .iter()
        .zip(&candidates)
        .map(|((id, display), name)| {
            if seen[name.as_str()] > 1 && by_display[display.as_str()] > 1 { format!("{display} ({id})") } else { name.clone() }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn internal(id: i64) -> Option<String> {
        match id {
            1007 => Some("red_cape".to_string()),
            1021 => Some("blue_cape".to_string()),
            1022 | 1023 => Some("same_name".to_string()),
            _ => None,
        }
    }

    #[test]
    fn humanize_capitalizes_and_spaces() {
        assert_eq!(humanize("blue_cape"), "Blue cape");
        assert_eq!(humanize(""), "");
    }

    #[test]
    fn unique_names_are_untouched() {
        let groups = vec![(1, "Logs".to_string()), (2, "Coal".to_string())];
        assert_eq!(shown_names(&groups, internal), vec!["Logs", "Coal"]);
    }

    #[test]
    fn shared_names_take_the_internal_name() {
        let groups = vec![(1007, "Cape".to_string()), (1021, "Cape".to_string()), (5, "Coal".to_string())];
        assert_eq!(shown_names(&groups, internal), vec!["Red cape", "Blue cape", "Coal"]);
    }

    #[test]
    fn colliding_or_missing_internal_names_fall_back_to_the_id() {
        let groups = vec![(1022, "Cape".to_string()), (1023, "Cape".to_string()), (9, "Cape".to_string()), (1007, "Cape".to_string())];
        assert_eq!(shown_names(&groups, internal), vec!["Cape (1022)", "Cape (1023)", "Cape (9)", "Red cape"]);
    }
}

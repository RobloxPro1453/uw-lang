//! Which known names a person may have meant: `agent_killed` -> `agent_killed_or_wounded`.

/// Up to four of `names` that come near `wanted`: the ones spelled almost like it, else the ones that share
/// words with it, the most shared first.
pub fn near<'n>(wanted: &str, names: impl Iterator<Item = &'n str>) -> Vec<&'n str> {
    let parts = |name: &str| name.split('_').map(|part| part.trim_end_matches('s').to_lowercase()).filter(|part| part.len() > 2).collect::<Vec<_>>();
    let wanted_parts = parts(wanted);
    let limit = (wanted.len() / 3).clamp(1, 3);
    let mut found: Vec<(usize, usize, usize, &str)> = names
        .filter_map(|name| {
            let far = if name.len().abs_diff(wanted.len()) <= limit { distance(wanted, name) } else { usize::MAX };
            if far <= limit {
                return Some((0, far, name.len(), name));
            }
            let there = parts(name);
            let shared = wanted_parts.iter().filter(|part| there.contains(part)).count();
            (shared > 0).then_some((1, wanted_parts.len() - shared, name.len(), name))
        })
        .collect();
    found.sort_unstable();
    found.dedup();
    // when some share more words than others, those are meant
    let best = found.first().map(|(how, less, ..)| (*how, *less));
    found.into_iter().filter(|(how, less, ..)| Some((*how, *less)) == best).map(|(.., name)| name).take(4).collect()
}

fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut corner = std::mem::replace(&mut row[0], i + 1);
        for (j, y) in b.iter().enumerate() {
            let next = (corner + usize::from(x != *y)).min(row[j] + 1).min(row[j + 1] + 1);
            corner = std::mem::replace(&mut row[j + 1], next);
        }
    }
    row[b.len()]
}

#[cfg(test)]
mod tests {
    use super::near;

    #[test]
    fn a_name_is_found_by_its_spelling_or_its_words() {
        let names = ["agent_killed_or_wounded", "agent_spawn", "tab_pressed", "before_mission_start"];
        assert_eq!(near("agent_killed", names.into_iter()), ["agent_killed_or_wounded"]);
        assert_eq!(near("tab_presed", names.into_iter()), ["tab_pressed"]);
        assert_eq!(near("agent", names.into_iter()), ["agent_spawn", "agent_killed_or_wounded"]);
        assert!(near("sunrise", names.into_iter()).is_empty());
        let stacks = ["num_companion_stacks", "stack_get_size", "gold"];
        assert_eq!(near("stack_count", stacks.into_iter()), ["stack_get_size", "num_companion_stacks"]);
    }
}

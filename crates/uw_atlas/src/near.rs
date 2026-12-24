//! Which known names a person may have meant: `agent_killed` -> `agent_killed_or_wounded`.

/// Up to four of `names` that come near `wanted`: the ones spelled almost like it, else the ones that share
/// words with it, the most shared first.
pub fn near<'n>(wanted: &str, names: impl Iterator<Item = &'n str>) -> Vec<&'n str> {
    fn parts(name: &str) -> impl Iterator<Item = &str> {
        name.split('_').map(|part| part.trim_end_matches('s')).filter(|part| part.len() > 2)
    }
    let same = |a: &str, b: &str| if a.is_ascii() && b.is_ascii() { a.eq_ignore_ascii_case(b) } else { a.to_lowercase() == b.to_lowercase() };
    let wanted_parts: Vec<&str> = parts(wanted).collect();
    let limit = (wanted.len() / 3).clamp(1, 3);
    let mut found: Vec<(usize, usize, usize, &str)> = names
        .filter_map(|name| {
            let far = if name.len().abs_diff(wanted.len()) <= limit { distance(wanted, name, limit) } else { usize::MAX };
            if far <= limit {
                return Some((0, far, name.len(), name));
            }
            let shared = wanted_parts.iter().filter(|part| parts(name).any(|there| same(there, part))).count();
            (shared > 0).then_some((1, wanted_parts.len() - shared, name.len(), name))
        })
        .collect();
    found.sort_unstable();
    found.dedup();
    // when some share more words than others, those are meant
    let best = found.first().map(|(how, less, ..)| (*how, *less));
    found.into_iter().filter(|(how, less, ..)| Some((*how, *less)) == best).map(|(.., name)| name).take(4).collect()
}

/// How many letters lie between two names; more than `limit` when there are more. An editor asks this of every name there
/// is, once for each mistake.
pub fn distance(a: &str, b: &str, limit: usize) -> usize {
    if a.is_ascii() && b.is_ascii() { between(a.as_bytes(), b.as_bytes(), limit) } else { between(&a.chars().collect::<Vec<_>>(), &b.chars().collect::<Vec<_>>(), limit) }
}

fn between<T: PartialEq>(a: &[T], b: &[T], limit: usize) -> usize {
    let mut short = [0usize; 64];
    let mut long = Vec::new();
    let row = if b.len() < short.len() {
        &mut short[..=b.len()]
    } else {
        long.resize(b.len() + 1, 0);
        &mut long[..]
    };
    row.iter_mut().enumerate().for_each(|(n, far)| *far = n);
    for (i, x) in a.iter().enumerate() {
        let mut corner = std::mem::replace(&mut row[0], i + 1);
        let mut least = i + 1;
        for (j, y) in b.iter().enumerate() {
            let next = (corner + usize::from(x != y)).min(row[j] + 1).min(row[j + 1] + 1);
            corner = std::mem::replace(&mut row[j + 1], next);
            least = least.min(next);
        }
        // it never becomes less
        if least > limit {
            return usize::MAX;
        }
    }
    row[b.len()]
}

#[cfg(test)]
mod tests {
    use super::near;

    #[test]
    fn letters_are_counted_up_to_a_limit() {
        for (a, b, far) in [("gold", "golld", 1), ("abc", "", 3), ("", "ab", 2), ("tax", "xat", 2), ("köy", "koy", 1)] {
            assert_eq!(super::distance(a, b, 3), far, "{a} {b}");
        }
        assert!(super::distance("abcdef", "uvwxyz", 2) > 2);
        assert_eq!(super::distance(&"a".repeat(80), &"a".repeat(79), 3), 1);
    }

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

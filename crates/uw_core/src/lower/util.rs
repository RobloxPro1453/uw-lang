//! Free helpers of the lowering pass: block/statement visitors, text and placeholder helpers.

use super::*;

/// The local kind a list parameter gets: `list` or `list:troop` (its elements' kind).
pub(super) fn is_list_kind(kind: &str) -> bool {
    kind == "list" || kind.starts_with("list:")
}

/// The numbering a field of `kind` shares: a town, castle or village is a party (one slot array per party).
pub(super) fn slot_space(kind: &str) -> &str {
    match kind {
        "town" | "castle" | "village" => "party",
        other => other,
    }
}

/// The kit's slot constant families (`slot_<family>_*`) that live on objects of a slot space:
/// the `[families]` table of `kit-meta/slot_bases.toml` (F12, derived mechanically from
/// `kit-meta/easy/slots.json` by `py/slot_bases.py`), as carried by `data`.
///
/// Fallback, when `data` carries no (or an empty) entry for `space` — a hand-built
/// `CoreData::default()`, or a space with no present family such as `scene_prop`: the former
/// hand lists, and `[space]` for every other space. On the committed data the table and the
/// fallback agree, so `kit_highest_slot` results are unchanged.
pub(super) fn slot_families(data: &CoreData, space: &str) -> Vec<String> {
    if let Some(families) = data.slot_families.get(space) {
        if !families.is_empty() {
            return families.clone();
        }
    }
    match space {
        "party" => ["party", "town", "center", "village", "castle", "cattle", "production"]
            .iter()
            .map(|family| (*family).to_owned())
            .collect(),
        "troop" => ["troop", "lady", "lord"]
            .iter()
            .map(|family| (*family).to_owned())
            .collect(),
        other => vec![other.to_owned()],
    }
}

/// The troop id (without `trp_`) holding the text variable locked as `<feature>_<name>`.
pub(super) fn text_record(lock_name: &str) -> String {
    format!("uwtext_{lock_name}")
}

/// A text value: a quick string or one of the string registers.
pub(super) fn is_text_arg(arg: &Arg) -> bool {
    match arg {
        Arg::Text(_) => true,
        Arg::Name(name) => is_str_reg(name),
        _ => false,
    }
}

/// `s0`..`s67`: a string register name.
pub(super) fn is_str_reg(name: &str) -> bool {
    name.strip_prefix('s')
        .is_some_and(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
}

/// True when a `return` sits inside this statement's own blocks (an `if` or `for` body), so it can stop the
/// function before the statements after it.
pub(super) fn stmt_returns_inside(stmt: &Stmt) -> bool {
    match stmt {
        Stmt::If {
            then, otherwise, ..
        } => block_returns(then) || otherwise.as_ref().is_some_and(block_returns),
        Stmt::For { body, .. } | Stmt::While { body, .. } => block_returns(body),
        Stmt::Attempt { arms, .. } => arms.iter().any(block_returns),
        _ => false,
    }
}

/// True when a `break` (`breaks_only`) or a `break`/`continue` of the loop whose body this is sits in `body`:
/// in its `if`s, not in a loop inside it (that one's own) nor in an `after` (an error there).
pub(super) fn block_jumps(body: &Block, breaks_only: bool) -> bool {
    body.iter().any(|stmt| match stmt {
        Stmt::Break { .. } => true,
        Stmt::Continue { .. } => !breaks_only,
        Stmt::If {
            then, otherwise, ..
        } => {
            block_jumps(then, breaks_only)
                || otherwise
                    .as_ref()
                    .is_some_and(|b| block_jumps(b, breaks_only))
        }
        Stmt::Attempt { arms, .. } => arms.iter().any(|arm| block_jumps(arm, breaks_only)),
        _ => false,
    })
}

/// True when a `break`/`continue` sits inside this statement's own `if` blocks, so the statements after it in
/// the turn must check the loop's stop flag.
pub(super) fn stmt_jumps_inside(stmt: &Stmt) -> bool {
    match stmt {
        Stmt::If {
            then, otherwise, ..
        } => block_jumps(then, false) || otherwise.as_ref().is_some_and(|b| block_jumps(b, false)),
        Stmt::Attempt { arms, .. } => arms.iter().any(|arm| block_jumps(arm, false)),
        _ => false,
    }
}

/// True when any `return` (with or without a value) is inside `body`.
pub(super) fn block_returns(body: &Block) -> bool {
    body.iter()
        .any(|stmt| matches!(stmt, Stmt::Return { .. }) || stmt_returns_inside(stmt))
}

pub(super) fn stmt_span(stmt: &Stmt) -> Span {
    match stmt {
        Stmt::If { span, .. }
        | Stmt::For { span, .. }
        | Stmt::While { span, .. }
        | Stmt::Break { span }
        | Stmt::Continue { span }
        | Stmt::Require { span, .. }
        | Stmt::Attempt { span, .. }
        | Stmt::Return { span, .. } => *span,
        _ => Span::default(),
    }
}

/// Why an `inline fn` body cannot be written into its calls, if it cannot: one with a value is `let`s and a final
/// `return`; one without never `return`s (a script could stop there, the caller cannot).
pub(super) fn inline_body_problem(ret_tuple: &[Ident], body: &Block) -> Option<&'static str> {
    if !ret_tuple.is_empty() {
        return Some("an inline function cannot give a tuple; write a plain `fn`");
    }
    if block_returns_value(body) {
        let (last, lets) = body.split_last()?;
        let lets_ok = lets.iter().all(|s| matches!(s, Stmt::Let { .. }));
        if !lets_ok || !matches!(last, Stmt::Return { value: Some(_), .. }) {
            return Some(
                "an inline function that gives a value is `let` lines and one `return` at the end \
                 (`inline fn clamp(x: number, lo: number, hi: number) -> number { return min(max(x, lo), hi) }`); \
                 write a plain `fn` for anything longer",
            );
        }
        return None;
    }
    if block_has_return(body) {
        return Some(
            "an inline function without a value cannot `return` (the caller would stop too); use `if`",
        );
    }
    if block_has_named_after(body) {
        return Some(
            "`after … as NAME` names one timer, and an inline body is written once per call; write a plain `fn`",
        );
    }
    None
}

pub(super) fn block_has_named_after(body: &Block) -> bool {
    body.iter().any(|stmt| match stmt {
        Stmt::After { name: Some(_), .. } => true,
        Stmt::After { body, .. } => block_has_named_after(body),
        Stmt::If {
            then, otherwise, ..
        } => block_has_named_after(then) || otherwise.as_ref().is_some_and(block_has_named_after),
        Stmt::For { body, .. } | Stmt::While { body, .. } => block_has_named_after(body),
        Stmt::Attempt { arms, .. } => arms.iter().any(block_has_named_after),
        _ => false,
    })
}

/// The first `return` with no value inside `body`, if any.
pub(super) fn bare_return(body: &Block) -> Option<Span> {
    body.iter().find_map(|stmt| match stmt {
        Stmt::Return { value: None, span } => Some(*span),
        Stmt::If {
            then, otherwise, ..
        } => bare_return(then).or_else(|| otherwise.as_ref().and_then(bare_return)),
        Stmt::For { body, .. } | Stmt::While { body, .. } => bare_return(body),
        Stmt::Attempt { arms, .. } => arms.iter().find_map(bare_return),
        _ => None,
    })
}

/// True when every control-flow path through `body` returns a value (`return <expr>`).
pub(super) fn block_always_returns_value(body: &Block) -> bool {
    for stmt in body {
        match stmt {
            Stmt::Return { value: Some(_), .. } => return true,
            Stmt::Return { value: None, .. } => return false,
            Stmt::If {
                then,
                otherwise: Some(else_branch),
                ..
            } => {
                if block_always_returns_value(then) && block_always_returns_value(else_branch) {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

pub(super) fn block_has_return(body: &Block) -> bool {
    body.iter().any(|stmt| match stmt {
        Stmt::Return { .. } => true,
        Stmt::If {
            then, otherwise, ..
        } => block_has_return(then) || otherwise.as_ref().is_some_and(block_has_return),
        Stmt::For { body, .. } | Stmt::While { body, .. } => block_has_return(body),
        Stmt::Attempt { arms, .. } => arms.iter().any(block_has_return),
        _ => false,
    })
}

/// A value fit for a parameter default: a number, percent, bool or colour, or a negated number.
pub(super) fn is_plain_value(e: &Expr) -> bool {
    match e {
        Expr::Number { .. } | Expr::Percent { .. } | Expr::Bool { .. } | Expr::Color { .. } => true,
        Expr::Unary {
            neg: true,
            not: false,
            expr,
            ..
        } => matches!(**expr, Expr::Number { .. } | Expr::Percent { .. }),
        _ => false,
    }
}

pub(super) fn block_returns_value(body: &Block) -> bool {
    body.iter().any(|stmt| match stmt {
        Stmt::Return { value: Some(_), .. } => true,
        Stmt::If {
            then, otherwise, ..
        } => block_returns_value(then) || otherwise.as_ref().is_some_and(block_returns_value),
        Stmt::For { body, .. } | Stmt::While { body, .. } => block_returns_value(body),
        Stmt::Attempt { arms, .. } => arms.iter().any(block_returns_value),
        _ => false,
    })
}

/// A function body that changes nothing (for `--debug`, which runs a `when` once more to print it): only
/// `let`, `if`, `for` and `return`, and no call of any kind inside (a constant the body names is not
/// followed; `impure_call` follows the constants of the `when` itself). Erring on the safe side is fine: such a
/// `when` is printed whole as "not split" rather than run twice.
pub(super) fn block_is_pure(body: &Block) -> bool {
    body.iter().all(|stmt| match stmt {
        Stmt::Let { value, .. } | Stmt::LetTuple { value, .. } => !expr_has_call(value),
        Stmt::Return { value, .. } => value.as_ref().is_none_or(|v| !expr_has_call(v)),
        Stmt::If {
            cond,
            then,
            otherwise,
            ..
        } => {
            !expr_has_call(cond)
                && block_is_pure(then)
                && otherwise.as_ref().is_none_or(block_is_pure)
        }
        Stmt::For {
            iter, filter, body, ..
        } => {
            !expr_has_call(iter)
                && filter.as_ref().is_none_or(|f| !expr_has_call(f))
                && block_is_pure(body)
        }
        Stmt::While {
            cond, max, body, ..
        } => {
            !expr_has_call(cond)
                && max.as_ref().is_none_or(|m| !expr_has_call(m))
                && block_is_pure(body)
        }
        Stmt::Break { .. } | Stmt::Continue { .. } => true,
        Stmt::Require { cond, .. } => !expr_has_call(cond),
        Stmt::Attempt { arms, .. } => arms.iter().all(block_is_pure),
        _ => false,
    })
}

pub(super) fn expr_has_call(e: &Expr) -> bool {
    let mut found = false;
    visit_calls(e, &mut |_| found = true);
    found
}

/// Every call inside an expression (text holes, indexes, tuples and operands too).
pub(super) fn visit_calls<'e>(e: &'e Expr, f: &mut dyn FnMut(&'e Call)) {
    match e {
        Expr::Call(call) | Expr::Start { call, .. } | Expr::Wait { call, .. } => {
            f(call);
            for arg in &call.args {
                visit_calls(arg, f);
            }
        }
        Expr::Text { parts, .. } => {
            for part in parts {
                if let TextPart::Expr(inner) = part {
                    visit_calls(inner, f);
                }
            }
        }
        Expr::Tuple { items, .. } => items.iter().for_each(|item| visit_calls(item, f)),
        Expr::Index { index, .. } => visit_calls(index, f),
        Expr::Unary { expr, .. } => visit_calls(expr, f),
        Expr::Binary { left, right, .. } => {
            visit_calls(left, f);
            visit_calls(right, f);
        }
        Expr::Aggregate {
            value,
            iter,
            filter,
            ..
        } => {
            value
                .iter()
                .chain(Some(iter))
                .chain(filter)
                .for_each(|inner| visit_calls(inner, f));
        }
        // calls inside an `after` delay count (the body is a block, walked by statement walkers)
        Expr::After { delay, .. } => visit_calls(delay, f),
        _ => {}
    }
}

/// Every expression inside `e`, `e` first (call arguments, text holes, indexes, tuples and operands too).
pub(super) fn visit_exprs<'e>(e: &'e Expr, f: &mut dyn FnMut(&'e Expr)) {
    f(e);
    match e {
        Expr::Call(call) | Expr::Start { call, .. } | Expr::Wait { call, .. } => {
            call.args.iter().for_each(|arg| visit_exprs(arg, f))
        }
        Expr::Text { parts, .. } => {
            for part in parts {
                if let TextPart::Expr(inner) = part {
                    visit_exprs(inner, f);
                }
            }
        }
        Expr::Tuple { items, .. } => items.iter().for_each(|item| visit_exprs(item, f)),
        Expr::Index { index, .. } => visit_exprs(index, f),
        Expr::Unary { expr, .. } => visit_exprs(expr, f),
        Expr::Binary { left, right, .. } => {
            visit_exprs(left, f);
            visit_exprs(right, f);
        }
        Expr::Aggregate {
            value,
            iter,
            filter,
            ..
        } => {
            value
                .iter()
                .chain(Some(iter))
                .chain(filter)
                .for_each(|inner| visit_exprs(inner, f));
        }
        Expr::After { delay, .. } => visit_exprs(delay, f),
        _ => {}
    }
}

/// The parts of an `and`/`or` chain (`a and (b or c)` → a, b, c); anything else is one part.
pub(super) fn chain_parts<'e>(e: &'e Expr, out: &mut Vec<&'e Expr>) {
    match e {
        Expr::Binary {
            op: BinOp::And | BinOp::Or,
            left,
            right,
            ..
        } => {
            chain_parts(left, out);
            chain_parts(right, out);
        }
        other => out.push(other),
    }
}

/// Source words fit for a quick string: one line, no `{ }` (the engine reads those as holes), no `"`, short.
pub(super) fn debug_words(text: &str) -> String {
    let flat: String = text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .map(|c| match c {
            '{' => '(',
            '}' => ')',
            '"' => '\'',
            c => c,
        })
        .collect();
    if flat.chars().count() > 70 {
        format!("{}...", flat.chars().take(67).collect::<String>())
    } else {
        flat
    }
}

/// Levenshtein distance between two words (for "did you mean").
pub(super) fn edit_distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cur = row[j + 1];
            row[j + 1] = if ca == *cb {
                prev
            } else {
                1 + prev.min(row[j]).min(row[j + 1])
            };
            prev = cur;
        }
    }
    row[b.len()]
}

/// `name` and the number of arguments of a call pattern (`held({key})` → `held`, 1).
pub(super) fn call_signature(pattern: &str) -> Option<(String, usize)> {
    let (name, inner) = pattern.split_once('(')?;
    let inner = inner.strip_suffix(')')?;
    let count = if inner.trim().is_empty() {
        0
    } else {
        inner.split(',').count()
    };
    Some((name.to_owned(), count))
}

/// The placeholder names of a pattern's last part, in order (`key.held({key})` → `["key"]`).
pub(super) fn placeholders(pattern: &str) -> Vec<String> {
    let Some(last) = pattern.rsplit('.').next() else {
        return Vec::new();
    };
    let Some((_, inner)) = last.split_once('(') else {
        return Vec::new();
    };
    inner
        .trim_end_matches(')')
        .split(',')
        .map(|part| {
            part.trim()
                .trim_start_matches('{')
                .trim_end_matches('}')
                .to_owned()
        })
        .filter(|name| !name.is_empty())
        .collect()
}

/// `{name}` when the whole token is one placeholder.
pub(super) fn whole_placeholder(token: &str) -> Option<&str> {
    let inner = token.strip_prefix('{')?.strip_suffix('}')?;
    if inner.contains('{') || inner.contains('}') {
        return None;
    }
    Some(inner.trim())
}

/// Fills `{name}` inside a name; the error carries the missing placeholder.
pub(super) fn substitute_text(token: &str, subst: &Subst) -> Result<String, String> {
    let mut out = String::new();
    let mut rest = token;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let Some(close) = rest[open..].find('}') else {
            return Err(rest[open..].trim_matches('{').to_owned());
        };
        let name = rest[open + 1..open + close].trim();
        match subst.text(name) {
            Some(text) => out.push_str(text),
            None => return Err(name.to_owned()),
        }
        rest = &rest[open + close + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

pub(super) fn dotted(path: &Path) -> String {
    path.parts
        .iter()
        .map(|part| part.text.as_str())
        .collect::<Vec<_>>()
        .join(".")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    /// Families present in `kit-meta/easy/slots.json`, mechanically: each record's `family`,
    /// cross-checked against its `native` name (`slot_<family>_...`).
    fn slots_json_present_families() -> BTreeSet<String> {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../kit-meta/easy/slots.json");
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        let records: serde_json::Value =
            serde_json::from_str(&text).expect("slots.json is valid JSON");
        let mut present = BTreeSet::new();
        for record in records.as_array().expect("slots.json is an array") {
            let family = record["family"].as_str().expect("record family");
            let native = record["native"].as_str().expect("record native");
            assert!(
                native.starts_with(&format!("slot_{family}_")),
                "{native} does not start with slot_{family}_"
            );
            present.insert(family.to_owned());
        }
        present
    }

    #[test]
    fn slot_families_table_matches_slots_json_families() {
        let table = CoreData::slot_families_from_toml(SLOT_BASES_TOML, SLOT_BASES_PATH)
            .expect("slot_bases.toml [families] parses");
        let present = slots_json_present_families();
        let listed: Vec<&String> = table.values().flat_map(|fams| fams.iter()).collect();
        let listed_set: BTreeSet<&String> = listed.iter().copied().collect();
        assert_eq!(
            listed.len(),
            listed_set.len(),
            "a family is listed for two spaces: {table:?}"
        );
        assert_eq!(
            listed_set,
            present.iter().collect::<BTreeSet<_>>(),
            "slot_bases.toml [families] must list exactly the families present in easy/slots.json"
        );
        // The grouping policy the table encodes (party/troop are the multi-family spaces).
        assert_eq!(
            table.get("party").map(|fams| fams.join(",")),
            Some("party,town,center,village,castle,cattle,production".to_owned())
        );
        assert_eq!(
            table.get("troop").map(|fams| fams.join(",")),
            Some("troop,lady,lord".to_owned())
        );
        for (space, families) in &table {
            if space != "party" && space != "troop" {
                assert_eq!(families, &vec![space.clone()], "space `{space}` must be a singleton");
            }
        }
        assert!(
            !table.contains_key("scene_prop"),
            "scene_prop has no slots.json records; its omission is the documented fallback case"
        );
    }

    #[test]
    fn slot_families_fallback_without_table_matches_former_hand_lists() {
        let empty = CoreData::default();
        assert_eq!(
            slot_families(&empty, "party").join(","),
            "party,town,center,village,castle,cattle,production"
        );
        assert_eq!(slot_families(&empty, "troop").join(","), "troop,lady,lord");
        assert_eq!(slot_families(&empty, "quest"), vec!["quest".to_owned()]);
        assert_eq!(slot_families(&empty, "scene_prop"), vec!["scene_prop".to_owned()]);
        let builtin = CoreData::builtin().expect("load builtin CoreData");
        for space in ["party", "troop", "agent", "faction", "scene_prop"] {
            assert_eq!(
                slot_families(&builtin, space),
                slot_families(&empty, space),
                "table and fallback disagree for `{space}`"
            );
        }
    }

    #[test]
    fn kit_highest_slot_unchanged_between_table_and_fallback() {
        let atlas = Atlas::from_str(
            r#"{"schema": 1, "ops": [
                  {"name": "assign", "code": 1, "line": null, "signature": "", "lhs": true, "can_fail": false, "global_lhs": true}
                ], "hooks": ["game_start"], "ranges": [],
                "constants": [
                  {"name": "slot_party_a", "value": 10, "module": "module_constants.py", "line": null},
                  {"name": "slot_town_b", "value": 70, "module": "module_constants.py", "line": null},
                  {"name": "slot_center_c", "value": 30, "module": "module_constants.py", "line": null},
                  {"name": "slot_village_d", "value": 11, "module": "module_constants.py", "line": null},
                  {"name": "slot_castle_e", "value": 12, "module": "module_constants.py", "line": null},
                  {"name": "slot_cattle_f", "value": 13, "module": "module_constants.py", "line": null},
                  {"name": "slot_production_g", "value": 14, "module": "module_constants.py", "line": null},
                  {"name": "slot_troop_h", "value": 40, "module": "module_constants.py", "line": null},
                  {"name": "slot_lady_i", "value": 50, "module": "module_constants.py", "line": null},
                  {"name": "slot_lord_j", "value": 45, "module": "module_constants.py", "line": null},
                  {"name": "slot_agent_k", "value": 60, "module": "module_constants.py", "line": null}
                ],
                "tables": {}}"#,
        )
        .expect("inline atlas is valid");
        let with_table = CoreData::builtin().expect("load builtin CoreData");
        let fallback = CoreData::default();
        for kind in ["party", "town", "castle", "village"] {
            assert_eq!(kit_highest_slot(&atlas, &with_table, kind), 70, "{kind} (table)");
            assert_eq!(kit_highest_slot(&atlas, &fallback, kind), 70, "{kind} (fallback)");
        }
        assert_eq!(kit_highest_slot(&atlas, &with_table, "troop"), 50);
        assert_eq!(kit_highest_slot(&atlas, &fallback, "troop"), 50);
        assert_eq!(kit_highest_slot(&atlas, &with_table, "agent"), 60);
        assert_eq!(kit_highest_slot(&atlas, &fallback, "agent"), 60);
        assert_eq!(kit_highest_slot(&atlas, &with_table, "quest"), -1);
        assert_eq!(kit_highest_slot(&atlas, &fallback, "quest"), -1);
    }
}

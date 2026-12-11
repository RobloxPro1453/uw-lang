//! Impact report: when a mod replaces a Native entry's code, which Native entries are no longer
//! reached from anywhere (they will never open now).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use crate::model::{entry_hint, short, Model, Target};

/// Entries reachable before the cut but not after it, sorted: the engine's roots walked over the
/// outgoing edges between entries, once as it is and once ignoring the outgoing edges of every
/// entry in `cut`. A cut entry itself stays reachable when something reaches it.
#[allow(dead_code)]
pub fn unreachable_after(model: &Model, cut: &[Target]) -> Vec<Target> {
    let before = reachable(model, &[]);
    let after = reachable(model, cut);
    before.difference(&after).cloned().collect()
}

/// Plain-text report for `lost` (what [`unreachable_after`] returns): nothing when nothing is lost,
/// else a headline and one line per table, sorted by table name.
#[allow(dead_code)]
pub fn render(model: &Model, lost: &[Target]) -> String {
    if lost.is_empty() {
        return String::new();
    }
    let mut out =
        format!("impact: {} Native entries are no longer reached from anywhere:\n", lost.len());
    let mut by_table: BTreeMap<&str, Vec<&Target>> = BTreeMap::new();
    for target in lost {
        if let Target::Entry { table, .. } = target {
            by_table.entry(table.as_str()).or_default().push(target);
        }
    }
    for (table, targets) in by_table {
        let _ = write!(out, "  {table} ({}): ", targets.len());
        for (i, target) in targets.into_iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            out.push_str(&model.label(target));
            if let Target::Entry { table, index } = target {
                if let Some(hint) = entry_hint(table, &model.atlas.tables[table].entries[*index]) {
                    let _ = write!(out, " \"{}\"", short(&hint, 30));
                }
            }
        }
        out.push('\n');
    }
    out
}

/// One problem found by [`sal_b18_link_check`] (SAL-B18, plan G7 "link check").
///
/// Merge note: SAL-C18 (I8, world-relations link check) lands in this same file. Its
/// function and types must keep their own `sal_c18_` prefix so the two never collide;
/// this lane's names are all `sal_b18_*` / `SalB18*`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
#[allow(dead_code)]
pub enum SalB18LinkProblem {
    /// Surviving entry `from` still mentions deleted target `deleted`, through operation
    /// `via` (`None` for a plain data mention). One entry per mention site.
    BrokenLink { deleted: Target, from: Target, via: Option<String> },
    /// A target listed as deleted does not exist in the model at all (unknown table, or an
    /// index past the table's end — e.g. the caller passed a stale identity after records
    /// shifted). Reported, never silently skipped: this is the data-loss class, where a
    /// quiet pass would hide exactly the dangling links this check exists to catch.
    UnknownDeleted(Target),
}

/// Link check for deleted files (SAL-B18 / G7): every surviving entry that still links to a
/// deleted target is a compile error, listed with its source.
///
/// `deleted` is every entry that lived in the deleted file(s), given by stable identity in
/// `model` (table + index; per G7 a deleted record keeps its slot as a placeholder, so its
/// index never shifts under the caller). Links coming *from* a deleted entry are not
/// reported: that source is gone with its file. A deleted entry nobody links to is safe to
/// delete and yields nothing. Non-entry targets (globals, ops, constants) are name-keyed, so
/// a mention of one is still found by [`Model::incoming`] even after its definition is gone;
/// only entry targets can vanish silently, which is why those get the existence check in
/// [`SalB18LinkProblem::UnknownDeleted`].
///
/// Sorted by (deleted, from, via); duplicates in `deleted` are collapsed. Empty means every
/// deletion is link-safe. Wiring into the build gate is the integrator's step (this lane is
/// `impact.rs` only), so this is `#[allow(dead_code)]` until then.
#[allow(dead_code)]
pub fn sal_b18_link_check(model: &Model, deleted: &[Target]) -> Vec<SalB18LinkProblem> {
    let deleted_set: BTreeSet<Target> = deleted.iter().cloned().collect();
    let mut problems = Vec::new();
    for target in &deleted_set {
        if let Target::Entry { table, index } = target {
            let known = model
                .atlas
                .tables
                .get(table.as_str())
                .is_some_and(|t| *index < t.entries.len());
            if !known {
                problems.push(SalB18LinkProblem::UnknownDeleted(target.clone()));
                continue;
            }
        }
        for (table, index, op) in model.incoming(target) {
            let from = Target::Entry { table: table.clone(), index: *index };
            if deleted_set.contains(&from) {
                continue;
            }
            problems.push(SalB18LinkProblem::BrokenLink {
                deleted: target.clone(),
                from,
                via: op.clone(),
            });
        }
    }
    problems.sort();
    problems
}

/// Plain-text report for [`sal_b18_link_check`]: nothing when the check passes, else one line
/// per deleted target naming every surviving entry that still uses it ("menu_c: menu_b via
/// jump_to_menu, ..."), plus a line for deleted targets the model does not contain.
#[allow(dead_code)]
pub fn sal_b18_render(model: &Model, problems: &[SalB18LinkProblem]) -> String {
    if problems.is_empty() {
        return String::new();
    }
    let describe = |target: &Target| match target {
        // `model.label` would index past the table for an unknown entry; name it instead.
        Target::Entry { table, index }
            if model
                .atlas
                .tables
                .get(table.as_str())
                .is_none_or(|t| *index >= t.entries.len()) =>
        {
            format!("{table} #{index}")
        }
        _ => model.label(target),
    };
    let broken: Vec<&SalB18LinkProblem> = problems
        .iter()
        .filter(|p| matches!(p, SalB18LinkProblem::BrokenLink { .. }))
        .collect();
    let mut out = String::new();
    if !broken.is_empty() {
        let _ = write!(
            out,
            "link check: {} {} point{} at deleted entries:\n",
            broken.len(),
            if broken.len() == 1 { "link" } else { "links" },
            if broken.len() == 1 { "s" } else { "" }
        );
        let mut by_deleted: BTreeMap<&Target, Vec<&SalB18LinkProblem>> = BTreeMap::new();
        for problem in &broken {
            if let SalB18LinkProblem::BrokenLink { deleted, .. } = problem {
                by_deleted.entry(deleted).or_default().push(problem);
            }
        }
        for (deleted, sites) in by_deleted {
            let _ = write!(out, "  {}: ", describe(deleted));
            for (i, site) in sites.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                if let SalB18LinkProblem::BrokenLink { from, via, .. } = site {
                    out.push_str(&describe(from));
                    if let Some(op) = via {
                        let _ = write!(out, " via {op}");
                    }
                }
            }
            out.push('\n');
        }
    }
    let unknown: Vec<&Target> = problems
        .iter()
        .filter_map(|p| match p {
            SalB18LinkProblem::UnknownDeleted(target) => Some(target),
            SalB18LinkProblem::BrokenLink { .. } => None,
        })
        .collect();
    if !unknown.is_empty() {
        let _ = write!(
            out,
            "link check: {} deleted target{} do{} not exist in the model and were not skipped: {}\n",
            unknown.len(),
            if unknown.len() == 1 { "" } else { "s" },
            if unknown.len() == 1 { "es" } else { "" },
            unknown.iter().map(|t| describe(t)).collect::<Vec<_>>().join(", ")
        );
    }
    out
}

/// Everything the engine's roots reach over entry-to-entry edges, not walking out of `cut` entries.
fn reachable(model: &Model, cut: &[Target]) -> BTreeSet<Target> {
    let mut seen = BTreeSet::new();
    let mut queue = model.engine_roots();
    while let Some(node) = queue.pop() {
        if !seen.insert(node.clone()) {
            continue;
        }
        if cut.contains(&node) {
            continue;
        }
        for (next, _op) in model.outgoing(&node) {
            if matches!(next, Target::Entry { .. }) && !seen.contains(next) {
                queue.push(next.clone());
            }
        }
    }
    seen
}

// ---------------------------------------------------------------------------------------------------
// SAL-C18 (I8) world-relations link check — its own region of this file. SAL-B18 adds a separate
// `sal_b18_*` fn + tests in a distinct region of the same file; keep the names/regions apart so
// the integrator merge stays textual, not semantic.
//
// Positions are the kit record layouts cited in `kit-meta/records/*.toml` (field order):
// parties: faction is field 5 (`module_parties.py:16`), party_template 4, ai_target 8 (0 = the
// documented "no target", `parties.toml`); party_templates: faction is field 4
// (`module_party_templates.py:16`); troops: faction is field 6 (`module_troops.py:19`), scene is
// the packed site at field 4 (low 16 bits, 0 = `no_scene`, `troops.toml`), and upgrade_1/2 are
// appended at 14/15 (0 = padding, trailing-absent when the record stops at 12/13 values, which
// the kit itself does). factions: relations at field 4 is `{"list": [[name, value], …]}` with
// bare faction names (real atlas shape). parties stacks (field 10) and party_templates stacks
// (field 6) are `{"list": [[troop, count, flags], …]}`. A target *value* that is present but
// missing, malformed or out of range is always a reported problem — never a silent skip; the
// only non-reports are the kit-documented sentinels above (0 / trailing-absent optionals).

/// One integer-index world relation: `source` field `pos` indexes into `target`.
struct SalC18Spec {
    source: &'static str,
    field: &'static str,
    pos: usize,
    target: &'static str,
    /// A stored 0 means "no target" (kit sentinel), not entry 0.
    none_zero: bool,
    /// The kit truncates trailing optional fields; absence is not a broken link.
    trailing_optional: bool,
    forbid_self: bool,
}

/// World-relation problems over the atlas in `model`, one line each, in a fixed spec order:
/// town/lord party -> faction & party template, troop (lord/recruit) -> faction, troop ->
/// scene site, troop upgrade tree -> troops, party/template stacks -> troops, and faction
/// relations -> factions by name (with the closest existing faction named when undefined).
#[allow(dead_code)] // wired into the report by the integrator
pub fn sal_c18_world_links(model: &Model) -> Vec<String> {
    let mut problems: Vec<String> = Vec::new();
    let specs: &[SalC18Spec] = &[
        SalC18Spec { source: "parties", field: "faction", pos: 5, target: "factions", none_zero: false, trailing_optional: false, forbid_self: false },
        SalC18Spec { source: "parties", field: "party_template", pos: 4, target: "party_templates", none_zero: false, trailing_optional: false, forbid_self: false },
        SalC18Spec { source: "parties", field: "ai_target", pos: 8, target: "parties", none_zero: true, trailing_optional: false, forbid_self: false },
        SalC18Spec { source: "party_templates", field: "faction", pos: 4, target: "factions", none_zero: false, trailing_optional: false, forbid_self: false },
        SalC18Spec { source: "troops", field: "faction", pos: 6, target: "factions", none_zero: false, trailing_optional: false, forbid_self: false },
        SalC18Spec { source: "troops", field: "upgrade_1", pos: 14, target: "troops", none_zero: true, trailing_optional: true, forbid_self: true },
        SalC18Spec { source: "troops", field: "upgrade_2", pos: 15, target: "troops", none_zero: true, trailing_optional: true, forbid_self: true },
    ];
    for spec in specs {
        let Some((source_table, target_table)) =
            sal_c18_tables(model, &mut problems, spec.source, spec.field, spec.target)
        else {
            continue;
        };
        let target_len = target_table.entries.len();
        for (index, entry) in source_table.entries.iter().enumerate() {
            let label = model.label(&Target::Entry { table: spec.source.into(), index });
            let Some(fields) = sal_c18_fields(&entry.value) else {
                problems.push(format!(
                    "{label}: {} -> {}: entry value is not a record array ({}), link unchecked",
                    spec.field, spec.target, sal_c18_kind(&entry.value)
                ));
                continue;
            };
            let Some(raw) = fields.get(spec.pos) else {
                if !spec.trailing_optional {
                    problems.push(format!(
                        "{label}: {} -> {}: field missing (record has {} values, position {}), link unchecked",
                        spec.field,
                        spec.target,
                        fields.len(),
                        spec.pos
                    ));
                }
                continue;
            };
            let Some(target_index) = raw.as_i64() else {
                problems.push(format!(
                    "{label}: {} -> {}: {} is not an integer index, link unchecked",
                    spec.field,
                    spec.target,
                    sal_c18_short(raw)
                ));
                continue;
            };
            if spec.none_zero && target_index == 0 {
                continue; // kit sentinel: no target (see region note), not entry 0
            }
            if target_index < 0 || target_index as usize >= target_len {
                problems.push(format!(
                    "{label}: {} -> {} index {target_index} out of range (0..{target_len})",
                    spec.field, spec.target
                ));
            } else if spec.forbid_self && target_index as usize == index {
                problems.push(format!(
                    "{label}: {} -> {} index {target_index} is the entry itself",
                    spec.field, spec.target
                ));
            }
        }
    }

    // Troop -> scene site: field 4 packs the site index in the low 16 bits
    // (`header_troops.py:82-87`); 0 is `no_scene`, not scene entry 0.
    if let Some((troops, scenes)) = sal_c18_tables(model, &mut problems, "troops", "scene", "scenes") {
        for (index, entry) in troops.entries.iter().enumerate() {
            let label = model.label(&Target::Entry { table: "troops".into(), index });
            let Some(fields) = sal_c18_fields(&entry.value) else {
                problems.push(format!(
                    "{label}: scene -> scenes: entry value is not a record array ({}), link unchecked",
                    sal_c18_kind(&entry.value)
                ));
                continue;
            };
            let Some(raw) = fields.get(4) else {
                problems.push(format!(
                    "{label}: scene -> scenes: field missing (record has {} values, position 4), link unchecked",
                    fields.len()
                ));
                continue;
            };
            let Some(packed) = raw.as_i64() else {
                problems.push(format!(
                    "{label}: scene -> scenes: {} is not a packed integer, link unchecked",
                    sal_c18_short(raw)
                ));
                continue;
            };
            if packed < 0 {
                problems.push(format!("{label}: scene -> scenes: packed value {packed} is negative"));
                continue;
            }
            let site = (packed as u64) & 0xffff;
            if site != 0 && site as usize >= scenes.entries.len() {
                problems.push(format!(
                    "{label}: scene -> scenes index {site} out of range (0..{}) (packed scene value {packed})",
                    scenes.entries.len()
                ));
            }
        }
    }

    // Party / party-template stacks -> troops (first element of each stack tuple).
    for (source, pos) in [("parties", 10usize), ("party_templates", 6usize)] {
        if let Some((table, troops)) = sal_c18_tables(model, &mut problems, source, "stacks", "troops") {
            for (index, entry) in table.entries.iter().enumerate() {
                let label = model.label(&Target::Entry { table: source.into(), index });
                let Some(fields) = sal_c18_fields(&entry.value) else {
                    problems.push(format!(
                        "{label}: stacks -> troops: entry value is not a record array ({}), link unchecked",
                        sal_c18_kind(&entry.value)
                    ));
                    continue;
                };
                let Some(raw_stacks) = fields.get(pos) else {
                    problems.push(format!(
                        "{label}: stacks -> troops: field missing (record has {} values, position {pos}), link unchecked",
                        fields.len()
                    ));
                    continue;
                };
                let Some(stacks) = sal_c18_fields(raw_stacks) else {
                    problems.push(format!(
                        "{label}: stacks -> troops: {} is not a stack list, link unchecked",
                        sal_c18_short(raw_stacks)
                    ));
                    continue;
                };
                for (slot, stack) in stacks.iter().enumerate() {
                    let first = stack.as_array().and_then(|tuple| tuple.first());
                    let Some(first) = first else {
                        problems.push(format!(
                            "{label}: stacks -> troops: stack #{slot} is not a non-empty tuple ({}), link unchecked",
                            sal_c18_short(stack)
                        ));
                        continue;
                    };
                    let Some(troop_index) = first.as_i64() else {
                        problems.push(format!(
                            "{label}: stacks -> troops: stack #{slot} troop {} is not an integer index, link unchecked",
                            sal_c18_short(first)
                        ));
                        continue;
                    };
                    if troop_index < 0 || troop_index as usize >= troops.entries.len() {
                        problems.push(format!(
                            "{label}: stacks -> troops index {troop_index} out of range (0..{}), stack #{slot}",
                            troops.entries.len()
                        ));
                    }
                }
            }
        }
    }

    // Faction -> faction relations, by bare faction name (or integer index when so stored).
    if let Some((factions, _)) = sal_c18_tables(model, &mut problems, "factions", "relations", "factions") {
        let mut names: Vec<&str> = Vec::new();
        for entry in &factions.entries {
            if let Some(name) = entry.name.as_deref() {
                names.push(name);
            }
        }
        for (index, entry) in factions.entries.iter().enumerate() {
            let label = model.label(&Target::Entry { table: "factions".into(), index });
            let Some(fields) = sal_c18_fields(&entry.value) else {
                problems.push(format!(
                    "{label}: relations -> factions: entry value is not a record array ({}), link unchecked",
                    sal_c18_kind(&entry.value)
                ));
                continue;
            };
            let Some(raw_relations) = fields.get(4) else {
                problems.push(format!(
                    "{label}: relations -> factions: field missing (record has {} values, position 4), link unchecked",
                    fields.len()
                ));
                continue;
            };
            let Some(relations) = sal_c18_fields(raw_relations) else {
                problems.push(format!(
                    "{label}: relations -> factions: {} is not a relation list, link unchecked",
                    sal_c18_short(raw_relations)
                ));
                continue;
            };
            for (slot, relation) in relations.iter().enumerate() {
                let first = relation.as_array().and_then(|pair| pair.first());
                let Some(first) = first else {
                    problems.push(format!(
                        "{label}: relations -> factions: relation #{slot} is not a pair ({}), link unchecked",
                        sal_c18_short(relation)
                    ));
                    continue;
                };
                if let Some(name) = first.as_str() {
                    let defined = factions.entries.iter().any(|candidate| {
                        candidate.name.as_deref() == Some(name)
                            || candidate.id.as_deref() == Some(name)
                            || candidate
                                .name
                                .as_deref()
                                .is_some_and(|n| n.eq_ignore_ascii_case(name))
                    });
                    if !defined {
                        let closest = sal_c18_closest(name, &names);
                        problems.push(match closest {
                            Some(closest) => format!(
                                "{label}: relations -> faction '{name}' undefined (factions table has {} entries); closest: faction.{closest}",
                                factions.entries.len()
                            ),
                            None => format!(
                                "{label}: relations -> faction '{name}' undefined (factions table has {} entries)",
                                factions.entries.len()
                            ),
                        });
                    }
                } else if let Some(faction_index) = first.as_i64() {
                    if faction_index < 0 || faction_index as usize >= factions.entries.len() {
                        problems.push(format!(
                            "{label}: relations -> factions index {faction_index} out of range (0..{}), relation #{slot}",
                            factions.entries.len()
                        ));
                    }
                } else {
                    problems.push(format!(
                        "{label}: relations -> factions: relation #{slot} target {} is neither a faction name nor an index, link unchecked",
                        sal_c18_short(first)
                    ));
                }
            }
        }
    }

    problems
}

/// Both tables of one relation, or one loud line naming the missing side (never a silent skip).
fn sal_c18_tables<'m>(
    model: &'m Model,
    problems: &mut Vec<String>,
    source: &str,
    field: &str,
    target: &str,
) -> Option<(&'m uw_atlas::Table, &'m uw_atlas::Table)> {
    let source_table = model.atlas.tables.get(source);
    let target_table = model.atlas.tables.get(target);
    match (source_table, target_table) {
        (Some(source_table), Some(target_table)) => Some((source_table, target_table)),
        (None, _) => {
            problems.push(format!(
                "sal-c18: {source}.{field} -> {target}: source table '{source}' missing from atlas"
            ));
            None
        }
        (_, None) => {
            problems.push(format!(
                "sal-c18: {source}.{field} -> {target}: target table '{target}' missing from atlas ({} {source} entries cannot be link-checked)",
                source_table.map_or(0, |table| table.entries.len())
            ));
            None
        }
    }
}

/// The list inside a record value: a plain array, or the `{"list": [...]}` wrapper troops use.
fn sal_c18_fields(value: &serde_json::Value) -> Option<&Vec<serde_json::Value>> {
    match value {
        serde_json::Value::Array(items) => Some(items),
        serde_json::Value::Object(map) => map.get("list")?.as_array(),
        _ => None,
    }
}

fn sal_c18_kind(value: &serde_json::Value) -> &'static str {
    match value {
        serde_json::Value::Null => "null",
        serde_json::Value::Bool(_) => "boolean",
        serde_json::Value::Number(_) => "number",
        serde_json::Value::String(_) => "string",
        serde_json::Value::Array(_) => "array",
        serde_json::Value::Object(_) => "object",
    }
}

fn sal_c18_short(value: &serde_json::Value) -> String {
    let text = value.to_string();
    if text.chars().count() <= 40 {
        text
    } else {
        let cut: String = text.chars().take(39).collect();
        format!("{cut}…")
    }
}

/// The existing faction name closest to `missing` (case-insensitive edit distance, then name).
fn sal_c18_closest<'a>(missing: &str, names: &[&'a str]) -> Option<&'a str> {
    let mut best: Option<(usize, &str)> = None;
    for name in names {
        let distance = sal_c18_edit_distance(&missing.to_lowercase(), &name.to_lowercase());
        let better = match best {
            None => true,
            Some((best_distance, best_name)) => {
                distance < best_distance || (distance == best_distance && *name < best_name)
            }
        };
        if better {
            best = Some((distance, name));
        }
    }
    best.map(|(_, name)| name)
}

fn sal_c18_edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut next = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            let cost = usize::from(ca != cb);
            next.push((next[j] + 1).min(row[j + 1] + 1).min(row[j] + cost));
        }
        row = next;
    }
    *row.last().unwrap_or(&0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model() -> Model {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/atlas_impact.json");
        Model::new(uw_atlas::Atlas::from_path(path).expect("fixture"))
    }

    fn menu(index: usize) -> Target {
        Target::Entry { table: "menus".into(), index }
    }

    fn script(index: usize) -> Target {
        Target::Entry { table: "scripts".into(), index }
    }

    fn broken(deleted: Target, from: Target, via: &str) -> SalB18LinkProblem {
        SalB18LinkProblem::BrokenLink { deleted, from, via: Some(via.into()) }
    }

    #[test]
    fn cutting_a_menu_hides_what_only_it_reached() {
        let model = model();
        // menus #0 start (a root) and the hook script reach menu a; a reaches b, b reaches c.
        assert_eq!(unreachable_after(&model, &[menu(1)]), vec![menu(2), menu(3)]);
    }

    #[test]
    fn cutting_a_later_menu_hides_only_what_follows_it() {
        let model = model();
        assert_eq!(unreachable_after(&model, &[menu(2)]), vec![menu(3)]);
    }

    #[test]
    fn nothing_cut_loses_nothing() {
        let model = model();
        assert!(unreachable_after(&model, &[]).is_empty());
        assert_eq!(render(&model, &[]), "");
    }

    /// SAL-B18 (data-loss class, independent test): deleting menu_c must name BOTH surviving
    /// users — menu_b and script_other — via their operation, never a silent pass.
    /// Fixture: menu_b -> mnu_c and script_other -> mnu_c (both jump_to_menu).
    #[test]
    fn sal_b18_link_check_reports_every_link_to_a_deleted_entry() {
        let model = model();
        let problems = sal_b18_link_check(&model, &[menu(3)]);
        assert_eq!(
            problems,
            vec![
                broken(menu(3), menu(2), "jump_to_menu"),
                broken(menu(3), script(1), "jump_to_menu"),
            ]
        );
        assert_eq!(
            sal_b18_render(&model, &problems),
            "link check: 2 links point at deleted entries:\n  menu_c: menu_b via jump_to_menu, script_other via jump_to_menu\n"
        );
    }

    /// Links whose source is itself deleted are gone with their file: deleting menu_b and
    /// menu_c together must not report menu_b -> menu_c, only the surviving users.
    #[test]
    fn sal_b18_link_check_ignores_links_from_deleted_sources() {
        let model = model();
        let problems = sal_b18_link_check(&model, &[menu(2), menu(3)]);
        assert_eq!(
            problems,
            vec![
                broken(menu(2), menu(1), "jump_to_menu"),
                broken(menu(3), script(1), "jump_to_menu"),
            ]
        );
    }

    /// Deleting an entry nothing links to (or deleting nothing) is link-safe: empty result,
    /// empty render — and a duplicated deleted target never double-reports.
    #[test]
    fn sal_b18_link_check_accepts_unreferenced_and_duplicate_deletions() {
        let model = model();
        assert!(sal_b18_link_check(&model, &[]).is_empty());
        assert!(sal_b18_link_check(&model, &[menu(0)]).is_empty());
        assert_eq!(sal_b18_render(&model, &[]), "");
        assert_eq!(
            sal_b18_link_check(&model, &[menu(3), menu(3)]),
            vec![
                broken(menu(3), menu(2), "jump_to_menu"),
                broken(menu(3), script(1), "jump_to_menu"),
            ]
        );
    }

    /// No silent skip (data-loss class): a deleted entry the model does not contain — stale
    /// index or unknown table — is reported as UnknownDeleted, alongside (never instead of)
    /// the real broken links, and the render says it was not skipped.
    #[test]
    fn sal_b18_link_check_never_skips_an_unknown_deleted_target() {
        let model = model();
        let problems = sal_b18_link_check(
            &model,
            &[menu(3), menu(99), Target::Entry { table: "nope".into(), index: 0 }],
        );
        assert_eq!(
            problems,
            vec![
                broken(menu(3), menu(2), "jump_to_menu"),
                broken(menu(3), script(1), "jump_to_menu"),
                SalB18LinkProblem::UnknownDeleted(menu(99)),
                SalB18LinkProblem::UnknownDeleted(Target::Entry {
                    table: "nope".into(),
                    index: 0,
                }),
            ]
        );
        assert_eq!(
            sal_b18_render(&model, &problems),
            "link check: 2 links point at deleted entries:\n  menu_c: menu_b via jump_to_menu, script_other via jump_to_menu\nlink check: 2 deleted targets do not exist in the model and were not skipped: menus #99, nope #0\n"
        );
    }

    #[test]
    fn render_lists_the_lost_entries_by_table() {
        let model = model();
        let lost = unreachable_after(&model, &[menu(1)]);
        assert_eq!(
            render(&model, &lost),
            "impact: 2 Native entries are no longer reached from anywhere:\n  menus (2): menu_b \"Hint b\", menu_c\n"
        );
    }
}

// ---------------------------------------------------------------------------------------------------
// SAL-C18 tests — separate region/module from SAL-B18's tests above (merge note at the fn).
#[cfg(test)]
mod sal_c18_tests {
    use super::*;

    /// A tiny complete world; `__TOKENS__` are replaced per test (defaults are the valid world).
    const SAL_C18_WORLD: &str = r#"{
      "schema": 1, "kit_hash": "sal-c18", "ops": [], "hooks": [], "ranges": [],
      "tables": {
        "factions": {"module":"module_factions","var":"factions","id_file":"ID_factions","id_prefix":"fac_","ref_tag":"fac",
          "entries": [
            {"index":0,"name":"no_faction","id":"fac_no_faction","dup":null,"line":1,"value":["no_faction","No Faction",0,0,{"list":[]},{"list":[]}]},
            {"index":1,"name":"arden","id":"fac_arden","dup":null,"line":2,"value":["arden","Arden",0,0,{"list":[["__REL__",-1.0]]},{"list":[]}]},
            {"index":2,"name":"swadia","id":"fac_swadia","dup":null,"line":3,"value":["swadia","Swadia",0,0,{"list":[]},{"list":[]}]}
          ]},
        "party_templates": {"module":"module_party_templates","var":"party_templates","id_file":"ID_party_templates","id_prefix":"pt_","ref_tag":"pt",
          "entries": [
            {"index":0,"name":"none","id":"pt_none","dup":null,"line":1,"value":["none","None",0,0,0,0,{"list":[]}]}
          ]},
        "parties": {"module":"module_parties","var":"parties","id_file":"ID_parties","id_prefix":"p_","ref_tag":"p",
          "entries": [
            {"index":0,"name":"town_1","id":"p_town_1","dup":null,"line":1,"value":["town_1","Town",0,0,0,__PARTY_FACTION__,0,0,0,[0,0],{"list":[[__STACK__,1,0]]}]}
          ]},
        "troops": {"module":"module_troops","var":"troops","id_file":"ID_troops","id_prefix":"trp_","ref_tag":"trp",
          "entries": [
            {"index":0,"name":"recruit","id":"trp_recruit","dup":null,"line":1,"value":["recruit","Recruit","Recruits",0,0,0,__TROOP_FACTION__,{"list":[]},0,0,0,0,0,0,__UPGRADE__,0]},
            {"index":1,"name":"lord_aldric","id":"trp_lord_aldric","dup":null,"line":2,"value":{"list":["lord_aldric","Lord Aldric","Lord Aldric",0,__SCENE__,0,1,{"list":[]},0,0,0,0]}},
            {"index":2,"name":"veteran","id":"trp_veteran","dup":null,"line":3,"value":["veteran","Veteran","Veterans",0,0,0,2,{"list":[]},0,0,0,0]}
          ]},
        "scenes": {"module":"module_scenes","var":"scenes","id_file":"ID_scenes","id_prefix":"scn_","ref_tag":"scn",
          "entries": [
            {"index":0,"name":"random_scene","id":"scn_random_scene","dup":null,"line":1,"value":["random_scene"]},
            {"index":1,"name":"town_scene","id":"scn_town_scene","dup":null,"line":2,"value":["town_scene"]}
          ]}
      }
    }"#;

    fn sal_c18_model(overrides: &[(&str, &str)]) -> Model {
        let defaults: &[(&str, &str)] = &[
            ("__REL__", "swadia"),
            ("__PARTY_FACTION__", "1"),
            ("__STACK__", "0"),
            ("__TROOP_FACTION__", "1"),
            ("__UPGRADE__", "2"),
            ("__SCENE__", "1"),
        ];
        let mut text = SAL_C18_WORLD.to_owned();
        for (token, default) in defaults {
            let value = overrides
                .iter()
                .find(|(from, _)| from == token)
                .map_or(*default, |(_, to)| *to);
            text = text.replace(token, value);
        }
        Model::new(uw_atlas::Atlas::from_str(&text).expect("sal-c18 world atlas"))
    }

    #[test]
    fn sal_c18_complete_world_has_no_broken_links() {
        // Kit sentinels in the valid world report nothing: ai_target 0, upgrade_2 0, the
        // lord's trailing-absent upgrades, and scene site 1 (entry pack 0).
        assert_eq!(sal_c18_world_links(&sal_c18_model(&[])), Vec::<String>::new());
    }

    #[test]
    fn sal_c18_missing_faction_indexes_name_source_and_target() {
        let problems = sal_c18_world_links(&sal_c18_model(&[
            ("__PARTY_FACTION__", "99"),
            ("__TROOP_FACTION__", "-1"),
        ]));
        assert!(
            problems.iter().any(|line| line == "p_town_1: faction -> factions index 99 out of range (0..3)"),
            "{problems:?}"
        );
        assert!(
            problems.iter().any(|line| line == "trp_recruit: faction -> factions index -1 out of range (0..3)"),
            "{problems:?}"
        );
    }

    #[test]
    fn sal_c18_undefined_relation_name_shows_the_closest_faction() {
        let problems = sal_c18_world_links(&sal_c18_model(&[("__REL__", "ardam")]));
        assert_eq!(
            problems,
            vec!["fac_arden: relations -> faction 'ardam' undefined (factions table has 3 entries); closest: faction.arden".to_owned()]
        );
    }

    #[test]
    fn sal_c18_upgrade_scene_and_stack_targets_are_checked() {
        // Scene 65635 packs entry point 1 with site 99; the scenes table has only 0..2.
        let problems = sal_c18_world_links(&sal_c18_model(&[
            ("__UPGRADE__", "999"),
            ("__SCENE__", "65635"),
            ("__STACK__", "999"),
        ]));
        assert!(
            problems.iter().any(|line| line == "trp_recruit: upgrade_1 -> troops index 999 out of range (0..3)"),
            "{problems:?}"
        );
        assert!(
            problems
                .iter()
                .any(|line| line == "trp_lord_aldric: scene -> scenes index 99 out of range (0..2) (packed scene value 65635)"),
            "{problems:?}"
        );
        assert!(
            problems
                .iter()
                .any(|line| line == "p_town_1: stacks -> troops index 999 out of range (0..3), stack #0"),
            "{problems:?}"
        );
    }

    #[test]
    fn sal_c18_short_records_and_missing_tables_are_reported_not_skipped() {
        const SHORT: &str = r#"{
          "schema": 1, "kit_hash": "sal-c18-short", "ops": [], "hooks": [], "ranges": [],
          "tables": {
            "parties": {"module":"module_parties","var":"parties","id_file":"ID_parties","id_prefix":"p_","ref_tag":"p",
              "entries": [
                {"index":0,"name":"town_1","id":"p_town_1","dup":null,"line":1,"value":["town_1","Town"]}
              ]}
          }
        }"#;
        let model = Model::new(uw_atlas::Atlas::from_str(SHORT).expect("short atlas"));
        let problems = sal_c18_world_links(&model);
        assert!(
            problems.iter().any(|line| line
                == "p_town_1: ai_target -> parties: field missing (record has 2 values, position 8), link unchecked"),
            "{problems:?}"
        );
        assert!(
            problems.iter().any(|line| line
                == "sal-c18: parties.faction -> factions: target table 'factions' missing from atlas (1 parties entries cannot be link-checked)"),
            "{problems:?}"
        );
    }
}

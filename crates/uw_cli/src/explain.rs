//! `uw explain <thing>`: what something in Native is, where it is defined and who uses it.
//!
//! Short by default (owner: long output tires); `--all` lists every use and the raw value. When
//! the name is not exact, the closest matches are listed instead (part of a name works).

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::OnceLock;

use crate::model::{entry_hint, entry_label, short, Detail, Model, Target, UseGroup, UseSite};

/// Uses shown per group in the short form.
const SHORT_SITES: usize = 5;
/// Groups shown in the short form.
const SHORT_GROUPS: usize = 4;
/// Matches listed when the name is not exact.
const MATCHES: usize = 12;

/// Explains `query`; a partial name lists what matches. `Err` only when nothing matches.
pub fn explain(model: &Model, query: &str, all: bool) -> Result<String, String> {
    let anlam = crate::anlam::get();
    match model.resolve(query) {
        Some(target) => {
            let mut out = render(model, &target, &model.describe(&target), all);
            let id = target_name(model, &target);
            out.push_str(&kit_part(&anlam.section(&[query, id.as_deref().unwrap_or("")], all)));
            Ok(out)
        }
        None => {
            // Not in the atlas, but maybe a core-language word (a core property, a std function) or a
            // diagnostic code: those live in the compiler's own catalogs, not in Native.
            if let Some(core) = core_explain(query, all) {
                return Ok(core.text);
            }
            // a word as UW writes it: `countMembersOfType`
            let named = crate::uw_names::operations(&model.atlas, query);
            if !named.is_empty() && !query.contains('_') {
                let one = |(said, op): &(String, String)| explain(model, op, all).map(|text| format!("{said}\n{text}"));
                return named.iter().map(one).collect::<Result<Vec<_>, _>>().map(|texts| texts.join("\n"));
            }
            // Not in the atlas: what the kit's meaning/trap notes say about the exact name, if anything.
            let kit = anlam.section(&[query], all);
            // `KingHarlaus`, `Troop.KingHarlaus`: the list knows it as `king_harlaus`
            let last = uw_core::pascal::snake(query.rsplit('.').next().unwrap_or(query));
            if last != query && model.resolve(&last).is_some() {
                return explain(model, &last, all);
            }
            match matches(model, query) {
                Ok(list) => Ok(format!("{list}{}", kit_part(&kit))),
                Err(_) if !kit.is_empty() => Ok(format!("{}\n{kit}", query.trim())),
                Err(message) => Err(message),
            }
        }
    }
}

/// The kit-notes block under an explanation (a blank line first), or nothing.
fn kit_part(section: &str) -> String {
    if section.is_empty() {
        String::new()
    } else {
        format!("\n{section}")
    }
}

/// The name a target is written as in the kit (`p_town_6`, `set_relation`, `$g_x`).
fn target_name(model: &Model, target: &Target) -> Option<String> {
    match target {
        Target::Entry { .. } => native_id(model, target),
        Target::Global(name) | Target::Op(name) | Target::Const(name) => Some(name.clone()),
    }
}

/// [`explain`] as one JSON object (`uw explain --json`, for the editor hovers): the name, what it is,
/// its Native id when it has one (`p_town_6`) and `text`, the plain output above.
pub fn explain_json(model: &Model, query: &str, all: bool) -> Result<String, String> {
    let text = explain(model, query, all)?;
    let (name, kind, native_id) = match model.resolve(query) {
        Some(target) => {
            let detail = model.describe(&target);
            (detail.label, detail.kind, native_id(model, &target))
        }
        // Not in the atlas: a core word or a diagnostic code still has a kind (and, for a core
        // property standing for exactly one Native operation, that operation as its native id).
        None => match core_explain(query, all) {
            Some(core) => (core.name, core.kind.to_owned(), core.native_id),
            // Not an exact name: `text` lists what matches, so there is no kind and no id.
            None => (query.trim().to_owned(), String::new(), None),
        },
    };
    Ok(serde_json::json!({
        "name": name,
        "kind": kind,
        "native_id": native_id,
        "text": text,
    })
    .to_string())
}

/// What a core-language word or a diagnostic code explains to: the canonical name, its kind, its
/// single Native operation when it has exactly one, and the plain text.
struct CoreExplain {
    name: String,
    kind: &'static str,
    native_id: Option<String>,
    text: String,
}

/// Explains a name the atlas does not know but the compiler does: a core property
/// (`agent.hit_points`, hand-made or from the kit vocabulary), a standard-library function
/// (`math.clamp`) or a diagnostic code from the `uw_diag` catalog (`E2`, `E0302`). Every line of
/// meaning comes from those catalogs (the property's own steps, the kit's `aciklama` notes, the
/// kit's meaning/trap files, the std source's own comment); nothing is invented here. `None` when
/// the name is none of those — an ambiguous bare last part (`hit_points` on several subjects)
/// included: it falls through to the match list instead of guessing.
fn core_explain(query: &str, all: bool) -> Option<CoreExplain> {
    let query = query.trim();
    if query.is_empty() || query.contains(char::is_whitespace) {
        return None;
    }
    // A called spelling (`key.held(alt)`, `math.clamp(1, 2, 3)`) explains the word without its arguments.
    let head = query.split('(').next().unwrap_or(query).trim();
    core_property(head, all)
        .or_else(|| std_function(head))
        .or_else(|| diag_code(query))
}

/// The core vocabulary (`CoreData::builtin`: hand-made properties plus the kit-generated ones),
/// parsed once. A vocabulary that does not parse explains nothing, like a meaning file that does
/// not parse: `uw explain` keeps working on the atlas alone.
fn core_properties() -> &'static [uw_core::lower::Property] {
    static PROPS: OnceLock<Vec<uw_core::lower::Property>> = OnceLock::new();
    PROPS.get_or_init(|| uw_core::lower::CoreData::builtin().map(|data| data.properties).unwrap_or_default())
}

/// The path without its call argument (`key.held({key})` -> `key.held`).
fn prop_stem(path: &str) -> &str {
    path.split('(').next().unwrap_or(path)
}

fn core_property(head: &str, all: bool) -> Option<CoreExplain> {
    let props = core_properties();
    let prop = props.iter().find(|prop| prop_stem(&prop.path) == head).or_else(|| {
        // A bare last part (`hit_points` is not bare-unique, `script_param_1` is) resolves only
        // when exactly one property ends with it.
        let mut hits = props.iter().filter(|prop| prop_stem(&prop.path).rsplit('.').next() == Some(head));
        match (hits.next(), hits.next()) {
            (Some(prop), None) => Some(prop),
            _ => None,
        }
    })?;

    let mut uses: Vec<&str> = Vec::new();
    if !prop.get.is_empty() {
        uses.push("value");
    }
    if !prop.set.is_empty() {
        uses.push("set");
    }
    if !prop.cond.is_empty() {
        uses.push("condition");
    }
    if !prop.run.is_empty() {
        uses.push("action");
    }
    let mut natives: Vec<String> = Vec::new();
    for step in prop.get.iter().chain(&prop.set).chain(&prop.cond).chain(&prop.run) {
        if !natives.contains(&step.op) {
            natives.push(step.op.clone());
        }
    }

    let mut text = format!("{}\n", prop.path);
    let _ = writeln!(
        text,
        "  what:     core property ({})",
        if prop.kit { "kit vocabulary" } else { "hand-made" }
    );
    if !uses.is_empty() {
        let _ = writeln!(text, "  uses:     {}", uses.join(", "));
    }
    if let Some(unit) = &prop.unit {
        let _ = writeln!(text, "  unit:     {unit}");
    }
    if let Some(set_unit) = &prop.set_unit {
        if prop.unit.as_deref() != Some(set_unit.as_str()) {
            let _ = writeln!(text, "  set unit: {set_unit}");
        }
    }
    if prop.vector {
        let _ = writeln!(text, "  vector:   yes");
    }
    if !natives.is_empty() {
        let _ = writeln!(text, "  native:   {}", natives.join(", "));
    }
    // The kit's own notes on the operations this word stands for (same catalog `uw words --core` prints).
    for native in &natives {
        if let Some((note, long)) = uw_core::lower::kit::op_doc(native) {
            let _ = writeln!(text, "  kit note ({native}): {}", clean_line(note));
            if all && !long.trim().is_empty() {
                let _ = writeln!(text, "  kit long ({native}): {}", clean_line(long));
            }
        }
    }
    let refs: Vec<&str> = natives.iter().map(String::as_str).collect();
    text.push_str(&kit_part(&crate::anlam::get().section(&refs, all)));

    Some(CoreExplain {
        name: prop.path.clone(),
        kind: "core property",
        native_id: (natives.len() == 1).then(|| natives[0].clone()),
        text,
    })
}

/// One line of catalog text: whitespace runs (line breaks included) become one space.
fn clean_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A standard-library function (`math.clamp`, also `std.math.clamp`): its signature and the comment
/// written above it in the std source, the same two the `uw words --core` listing reads.
fn std_function(head: &str) -> Option<CoreExplain> {
    let head = head.strip_prefix("std.").unwrap_or(head);
    let (feature, name) = head.split_once('.')?;
    if name.contains('.') || name.is_empty() {
        return None;
    }
    for (library, source) in uw_core::lower::std_sources() {
        if *library != feature {
            continue;
        }
        let lines: Vec<&str> = source.lines().collect();
        for (index, line) in lines.iter().enumerate() {
            let Some(rest) = line.trim_start().strip_prefix("fn ") else { continue };
            if rest.split('(').next().unwrap_or_default().trim() != name {
                continue;
            }
            let signature = line.trim().trim_end_matches('{').trim();
            let mut comment = Vec::new();
            let mut at = index;
            while at > 0 && lines[at - 1].trim_start().starts_with("//") {
                at -= 1;
                comment.insert(0, lines[at].trim_start().trim_start_matches('/').trim());
            }
            let mut text = format!("{feature}.{name}\n  what:     std function\n  fn:       {signature}\n");
            if !comment.is_empty() {
                let _ = writeln!(text, "  note:     {}", clean_line(&comment.join(" ")));
            }
            return Some(CoreExplain {
                name: format!("{feature}.{name}"),
                kind: "std function",
                native_id: None,
                text,
            });
        }
    }
    None
}

/// A diagnostic code in either spelling (`E2`, `E0302`): the catalog's own facts - canonical and
/// short spelling, symbolic name, severity - plus the plain-language meaning, fix and example.
fn diag_code(query: &str) -> Option<CoreExplain> {
    let info = uw_diag::code_info(query).or_else(|| uw_diag::code_info(&query.to_uppercase()))?;
    let mut text = format!("{}\n", info.long);
    match info.short {
        Some(short) => {
            let _ = writeln!(text, "  what:     error code ({short}, {})", info.name);
        }
        None => {
            let _ = writeln!(text, "  what:     error code ({})", info.name);
        }
    }
    let _ = writeln!(text, "  severity: {}", info.severity.word());
    if let Some(help) = uw_diag::code_help(info.long) {
        let _ = writeln!(text, "  meaning:  {}", help.meaning);
        let _ = writeln!(text, "  fix:      {}", help.fix);
        let _ = writeln!(text, "  example:  {}", help.example);
    }
    Some(CoreExplain { name: info.long.to_owned(), kind: "error code", native_id: None, text })
}

/// The kit id a target is written as (`p_town_6`); a global, an operation and a constant have none.
fn native_id(model: &Model, target: &Target) -> Option<String> {
    match target {
        Target::Entry { table, index } => model.atlas.tables[table].entries[*index].id.clone(),
        Target::Global(_) | Target::Op(_) | Target::Const(_) => None,
    }
}

/// Not an exact name: the things that match (Ok), or an error when nothing does.
fn matches(model: &Model, query: &str) -> Result<String, String> {
    let hits = model.search(query, MATCHES);
    if hits.is_empty() {
        let mut message = format!("'{query}' is not in Native, and no name contains it");
        let candidates: Vec<String> = model.atlas.all_ids().map(str::to_owned).collect();
        if let Some(candidate) = uw_diag::suggest(query, candidates.iter().map(String::as_str)) {
            let _ = write!(message, "; did you mean '{candidate}'?");
        }
        let shown = crate::examples::shown(query, 2);
        if !shown.is_empty() {
            let _ = write!(message, "\nNear it in UW:\n\n{}", shown.trim_end());
        }
        return Err(message);
    }
    let total = model.count(query);
    let mut out = format!("'{query}' is not an exact name. Things that match ({total}):\n");
    let width = hits.iter().map(|h| h.label.chars().count()).max().unwrap_or(0).min(44);
    for hit in &hits {
        let _ = write!(out, "  {:<width$}  {:<16}", hit.label, hit.kind);
        if let Some(hint) = &hit.hint {
            let _ = write!(out, "  \"{}\"", short(hint, 50));
        }
        out.push('\n');
    }
    if total > hits.len() {
        let _ = writeln!(out, "  … {} more", total - hits.len());
    }
    out.push_str("Run `uw explain <name>` with one of these, or `uw browse` to look around.
");
    Ok(out)
}

/// Plain-text form of a detail (also the CLI test surface): where it is used, then what it leads
/// to (the entries it mentions).
pub fn render(model: &Model, target: &Target, detail: &Detail, all: bool) -> String {
    let mut out = used_by(detail, all);
    out.push_str(&leads_to(model, target, all));
    out
}

/// The "used by" part: the entries that mention `detail`, grouped by table.
fn used_by(detail: &Detail, all: bool) -> String {
    let mut out = String::new();
    match &detail.hint {
        Some(hint) => {
            let _ = writeln!(out, "{}  ·  \"{}\"", detail.label, short(hint, 70));
        }
        None => {
            let _ = writeln!(out, "{}", detail.label);
        }
    }
    if let Some(tr) = &detail.tr {
        let _ = writeln!(out, "  tr:       \"{}\"", short(tr, 70));
    }
    let _ = writeln!(out, "  what:     {}", detail.kind);
    for note in &detail.notes {
        let _ = writeln!(out, "  note:     {note}");
    }
    if let Some(defined) = &detail.defined {
        let _ = writeln!(out, "  defined:  {defined}");
    }
    if all {
        if let Some(value) = &detail.value {
            let _ = writeln!(out, "  value:    {value}");
        }
    }
    let sites: usize = detail.uses.iter().map(|g| g.sites.len()).sum();
    if sites == 0 {
        out.push_str("  used by:  nothing in Native (no operation mentions it)\n");
        return out;
    }
    let _ = writeln!(
        out,
        "  used by:  {sites} {} ({} mentions)",
        if sites == 1 { "place" } else { "places" },
        detail.total_mentions
    );
    let groups = if all { detail.uses.len() } else { SHORT_GROUPS.min(detail.uses.len()) };
    out.push_str(&groups_text(&detail.uses, all));
    if !all && (groups < detail.uses.len() || detail.uses.iter().any(|g| g.sites.len() > SHORT_SITES)) {
        out.push_str("\n  (uw explain --all for everything, uw browse to click through)\n");
    }
    out
}

/// Groups of places: a table and its rows (the form under `used by` and `leads to`).
fn groups_text(groups: &[UseGroup], all: bool) -> String {
    let mut out = String::new();
    let shown_groups = if all { groups.len() } else { SHORT_GROUPS.min(groups.len()) };
    for group in groups.iter().take(shown_groups) {
        let _ = writeln!(out, "\n  {} ({})", group.table, group.sites.len());
        let shown = if all { group.sites.len() } else { SHORT_SITES.min(group.sites.len()) };
        let width = group.sites.iter().take(shown).map(|s| s.label.chars().count()).max().unwrap_or(0).min(44);
        for site in group.sites.iter().take(shown) {
            let _ = write!(out, "    {:<width$}  {:<30}  {}", site.label, site.place, site.ops_text());
            if let Some(hint) = &site.hint {
                let _ = write!(out, "  \"{}\"", short(hint, 40));
            }
            out.push('\n');
        }
        if shown < group.sites.len() {
            let _ = writeln!(out, "    … {} more", group.sites.len() - shown);
        }
    }
    if shown_groups < groups.len() {
        let rest: Vec<String> =
            groups[shown_groups..].iter().map(|g| format!("{} {}", g.sites.len(), g.table)).collect();
        let _ = writeln!(out, "\n  … and {}", rest.join(", "));
    }
    out
}

/// The "leads to" part: the entries `target` mentions, grouped by table (the other direction).
/// Nothing when it mentions no entry: globals and operations are not places.
fn leads_to(model: &Model, target: &Target, all: bool) -> String {
    // table -> index -> op -> count, in the order the entry mentions them.
    let mut by_table: BTreeMap<&str, BTreeMap<usize, BTreeMap<&str, usize>>> = BTreeMap::new();
    for (mentioned, op) in model.outgoing(target) {
        let Target::Entry { table, index } = mentioned else { continue };
        *by_table
            .entry(table.as_str())
            .or_default()
            .entry(*index)
            .or_default()
            .entry(op.as_deref().unwrap_or("data"))
            .or_default() += 1;
    }
    let mut groups: Vec<UseGroup> = by_table
        .into_iter()
        .map(|(table, sites)| UseGroup {
            table: table.to_owned(),
            sites: sites
                .into_iter()
                .map(|(index, ops)| {
                    let t = &model.atlas.tables[table];
                    let entry = &t.entries[index];
                    UseSite {
                        target: Target::Entry { table: table.to_owned(), index },
                        label: entry_label(&model.atlas, table, entry),
                        hint: entry_hint(table, entry),
                        place: match entry.line {
                            Some(line) => format!("{}.py:{line}", t.module),
                            None => format!("{}.py", t.module),
                        },
                        ops: ops.into_iter().map(|(op, n)| (op.to_owned(), n)).collect(),
                    }
                })
                .collect(),
        })
        .collect();
    if groups.is_empty() {
        return String::new();
    }
    groups.sort_by(|a, b| b.sites.len().cmp(&a.sites.len()).then(a.table.cmp(&b.table)));
    let sites: usize = groups.iter().map(|g| g.sites.len()).sum();
    let mut out = format!("\n  leads to: {sites} {}\n", if sites == 1 { "place" } else { "places" });
    out.push_str(&groups_text(&groups, all));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An atlas with no tables: every explain below must come from the core catalogs alone.
    fn empty_model() -> Model {
        let text = r#"{"schema":1,"kit_hash":null,"ops":[],"hooks":[],"ranges":[],"constants":[],"globals":[],"tables":{}}"#;
        Model::new(uw_atlas::Atlas::from_str(text).expect("inline atlas"))
    }

    #[test]
    fn explains_a_core_property_with_its_native_ops_and_kit_texts() {
        let model = empty_model();
        let out = explain(&model, "player.name", false).expect("core property explains");
        assert!(out.starts_with("player.name\n"), "{out}");
        assert!(out.contains("what:     core property (hand-made)"), "{out}");
        assert!(out.contains("uses:     value, set"), "{out}");
        assert!(out.contains("unit:     text"), "{out}");
        // The Native operations the word stands for (properties.toml steps, in order).
        assert!(out.contains("native:   str_store_troop_name, troop_set_name, party_set_name"), "{out}");
        // The kit's aciklama note and anlam meaning for those operations — catalog text, not ours.
        assert!(out.contains("kit note (str_store_troop_name): "), "{out}");
        assert!(out.contains("kit:      (operation) "), "{out}");
        assert!(!out.contains("kit long"), "the long note is --all only: {out}");
        let all = explain(&model, "player.name", true).expect("--all explains");
        assert!(all.contains("kit long (str_store_troop_name): "), "{all}");

        // A kit-vocabulary property: several operations, so the JSON native id stays null.
        let out = explain(&model, "agent.hit_points", false).expect("kit property explains");
        assert!(out.contains("core property (kit vocabulary)"), "{out}");
        assert!(out.contains("store_agent_hit_points"), "{out}");
        assert!(out.contains("agent_set_hit_points"), "{out}");
        let object: serde_json::Value =
            serde_json::from_str(&explain_json(&model, "agent.hit_points", false).expect("json")).expect("one object");
        assert_eq!(object["name"], "agent.hit_points");
        assert_eq!(object["kind"], "core property");
        assert!(object["native_id"].is_null(), "two Native operations, no single id: {object}");

        // A property of exactly one operation carries it as the native id; a called spelling works too.
        let object: serde_json::Value =
            serde_json::from_str(&explain_json(&model, "player.agent(x)", false).expect("json")).expect("one object");
        assert_eq!(object["name"], "player.agent");
        assert_eq!(object["native_id"], "get_player_agent_no");
    }

    #[test]
    fn explains_a_std_function_from_its_source() {
        let model = empty_model();
        let out = explain(&model, "math.clamp", false).expect("std function explains");
        assert!(out.starts_with("math.clamp\n"), "{out}");
        assert!(out.contains("what:     std function"), "{out}");
        assert!(out.contains("fn:       fn clamp(x: number, lo: number, hi: number) -> number"), "{out}");
        assert!(out.contains("kept between"), "the comment above the fn in std/math.uw: {out}");
        let object: serde_json::Value =
            serde_json::from_str(&explain_json(&model, "std.math.clamp", false).expect("json")).expect("one object");
        assert_eq!(object["name"], "math.clamp");
        assert_eq!(object["kind"], "std function");
        assert!(object["native_id"].is_null(), "{object}");
        assert!(explain(&model, "fallback", false).is_err(), "a bare std name is not guessed");
        // ...unless a core property ends with it uniquely (`value.clamp`): then the property answers.
        let bare = explain(&model, "clamp", false).expect("unique bare property explains");
        assert!(bare.starts_with("value.clamp"), "{bare}");
    }

    #[test]
    fn explains_a_diagnostic_code_from_the_catalog() {
        let model = empty_model();
        for spelling in ["E2", "E0302", "e0302"] {
            let out = explain(&model, spelling, false).expect("code explains");
            assert!(out.starts_with("E0302\n"), "{spelling}: {out}");
            assert!(out.contains("error code (E2, E2_TYPE_MISUSE)"), "{out}");
            assert!(out.contains("severity: error"), "{out}");
            assert!(out.contains("meaning:  An operator or expression got a value of the wrong kind"), "{out}");
            assert!(out.contains("fix:      Use values of the kind the operator expects"), "{out}");
            assert!(out.contains("example:  gold + 100"), "{out}");
        }
        // Legacy long-only codes explain too (E0203: too few Native arguments).
        let out = explain(&model, "E0203", false).expect("legacy code explains");
        assert!(out.contains("error code (E0203_TOO_FEW)"), "{out}");
        assert!(out.contains("meaning:"), "{out}");
        assert!(out.contains("fix:"), "{out}");
        assert!(out.contains("example:"), "{out}");
        let object: serde_json::Value =
            serde_json::from_str(&explain_json(&model, "E2", false).expect("json")).expect("one object");
        assert_eq!(object["name"], "E0302");
        assert_eq!(object["kind"], "error code");
        assert!(object["native_id"].is_null(), "{object}");
    }

    #[test]
    fn ambiguous_bare_core_name_is_not_guessed() {
        let model = empty_model();
        // `hit_points` ends several properties (agent/prop/item): no single core word to show.
        let err = explain(&model, "hit_points", false).expect_err("ambiguous bare name fails");
        assert!(err.contains("is not in Native"), "{err}");
        // A bare last part only one property ends with does resolve.
        let out = explain(&model, "script_param_1", false).expect("unique bare core name explains");
        assert!(out.starts_with("game.script_param_1"), "{out}");
    }
}

//! `uw words [folder] [--json]`: every name a `.uw` file may use — the project's game names, the
//! `fn` words of `lib/*.uw` and `fns/*.uw`, the object fields (`player.gold`) those fns define and
//! the language keywords — one line each, for the VS Code completion (T-104).
//!
//! The names are not copied here: game names come from `names.uw` (or the `uw new` rule), words
//! from the same `lib`/`fns` parse `uw build-project` uses, and the hints from the atlas entries.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use uw_atlas::Atlas;

use crate::model::{entry_hint, kind_of};

/// Names shown for one topic.
const MOST_WORDS: usize = 25;

const USAGE: &str = "usage:
  uw words [<topic or part of a name>] [folder] [--json] [--atlas <atlas.json>]
      \"money\", \"every day\", \"win a battle\": lines that do it, then the words that have to do with it;
      without: list every name a .uw file may use, one per line;
      --json: {\"label\":\"praven\",\"kind\":\"name|word|field|keyword\",\"detail\":\"…\", \"table\":\"parties\"|null}
      table: the raw atlas table of a game name (parties, ...); null for word/field/keyword
  uw words --core
      every word of the core language as JSON lines, for editors (kit vocabulary + std + hooks)
  uw words --editor-json
      the compiler's own vocabulary as one JSON document for editor generators: the closed
      keyword contract (kit-meta/core/words.toml, tied to parse.rs), context words (types,
      units, literals, operators), object kinds, kit constants and the std library's functions";

/// The parser's closed keyword contract (`kit-meta/core/words.toml`), compiled in exactly like
/// the compiler's own copy: `crates/uw_core/tests/word_contract.rs` keeps its `[[word]]` list
/// equal to what `parse.rs` matches, so editors never carry a hand-written word list.
const WORDS_TOML: &str = include_str!("../../../kit-meta/core/words.toml");

/// The kit's easy constants as committed (`uw easy` writes it), the same file `uw_core` embeds.
const CONSTANTS_JSON: &str = include_str!("../../../kit-meta/easy/constants.json");

/// One entry of the keyword contract: `table` is `word` (a parser keyword) or `context_word`
/// (a word with a meaning only in one place: a type, a unit, an aggregate).
struct ContractWord {
    table: String,
    name: String,
    role: String,
    status: String,
}

/// Reads `[[word]]` and `[[context_word]]` entries of `words.toml`; `[[old_word]]` (retired
/// spellings that are ordinary names today) is deliberately left out.
fn contract_words() -> Vec<ContractWord> {
    let mut out = Vec::new();
    let mut current: Option<ContractWord> = None;
    for raw in WORDS_TOML.lines() {
        let line = raw.trim();
        if line.starts_with("[[") && line.ends_with("]]") {
            if let Some(done) = current.take() {
                out.push(done);
            }
            let table = &line[2..line.len() - 2];
            if table == "word" || table == "context_word" {
                current = Some(ContractWord {
                    table: table.to_owned(),
                    name: String::new(),
                    role: String::new(),
                    status: String::new(),
                });
            }
            continue;
        }
        let Some(entry) = current.as_mut() else { continue };
        if let Some(value) = toml_unquoted(line, "name") {
            entry.name = value;
        } else if let Some(value) = toml_unquoted(line, "role") {
            entry.role = value;
        } else if let Some(value) = toml_unquoted(line, "status") {
            entry.status = value;
        }
    }
    if let Some(done) = current.take() {
        out.push(done);
    }
    out
}

/// The value of a plain `key = "value"` line, when the line is exactly that key.
fn toml_unquoted(line: &str, key: &str) -> Option<String> {
    let rest = line.strip_prefix(key)?.trim_start().strip_prefix('=')?.trim_start();
    let value = rest.strip_prefix('"')?;
    let end = value.find('"')?;
    Some(value[..end].to_owned())
}

/// Counts for one category of the keyword contract (`word` / `context_word`).
fn contract_names(words: &[ContractWord], table: &str, role: Option<&str>) -> Vec<String> {
    words
        .iter()
        .filter(|word| word.table == table && role.is_none_or(|wanted| word.role == wanted))
        .map(|word| word.name.clone())
        .collect()
}

/// The kit constants' metadata from the same `constants.json` `uw_core` embeds (`uw words --core`
/// reads it too); sorted by easy name, one per easy name.
#[derive(serde::Deserialize)]
struct ConstantInfo {
    easy: String,
    native: String,
    #[serde(default)]
    kind: String,
    #[serde(default)]
    family: String,
}

fn constant_infos() -> Vec<ConstantInfo> {
    let mut list: Vec<ConstantInfo> =
        serde_json::from_str::<Vec<ConstantInfo>>(CONSTANTS_JSON).unwrap_or_default();
    list.sort_by(|a, b| a.easy.cmp(&b.easy).then_with(|| a.native.cmp(&b.native)));
    list.dedup_by(|next, kept| next.easy == kept.easy);
    list
}

/// Subjects that are verbs/nouns in ordinary code, not object kinds (`play()`, `stop…`, `call(…)`,
/// `value.x`): the compiler's kit vocabulary has them as subjects, the type highlight must not
/// treat a user's identifier with those names as a type.
const NON_KIND_SUBJECTS: &[&str] = &["play", "stop", "call", "value"];

/// Every object kind the compiler knows: the kit vocabulary's subjects (`agent`, `troop`, …) and
/// the 27 record schemas' `kind` words (`menu`, `script`, …), read from the compiler's own data.
fn editor_kinds() -> Vec<String> {
    let mut kinds = BTreeSet::new();
    for op in uw_core::lower::kit::kit_ops() {
        if !op.subject.is_empty() && !NON_KIND_SUBJECTS.contains(&op.subject.as_str()) {
            kinds.insert(op.subject);
        }
    }
    if let Ok(schemas) = crate::embedded_meta::load_builtin_schemas() {
        for schema in schemas {
            if !schema.kind.is_empty() && !NON_KIND_SUBJECTS.contains(&schema.kind.as_str()) {
                kinds.insert(schema.kind);
            }
        }
    }
    kinds.into_iter().collect()
}

/// One standard-library function, read from the compiler's embedded std sources
/// (`uw_core::lower::std_sources`), with the comment lines directly above it as its note.
struct StdFunction {
    module: String,
    name: String,
    params: Vec<String>,
    path: String,
    note: String,
}

/// Every `fn` line of every `std/*.uw` source, in source order (the same scan `uw words --core`
/// uses, so the two outputs always list the same functions).
fn std_functions() -> Vec<StdFunction> {
    let mut out = Vec::new();
    for (feature, text) in uw_core::lower::std_sources() {
        let lines: Vec<&str> = text.lines().collect();
        for (index, line) in lines.iter().enumerate() {
            let Some(rest) = line.trim_start().strip_prefix("fn ") else { continue };
            let name = rest.split('(').next().unwrap_or_default().trim().to_owned();
            let params: Vec<String> = rest
                .split_once('(')
                .and_then(|(_, r)| r.split_once(')'))
                .map(|(inner, _)| inner.split(',').map(|p| p.trim().to_owned()).filter(|p| !p.is_empty()).collect())
                .unwrap_or_default();
            let mut comment = Vec::new();
            let mut at = index;
            while at > 0 && lines[at - 1].trim_start().starts_with("//") {
                at -= 1;
                comment.insert(0, lines[at].trim_start().trim_start_matches('/').trim());
            }
            out.push(StdFunction {
                module: (*feature).to_owned(),
                path: format!("{feature}.{name}({})", params.join(", ")),
                name,
                params,
                note: comment.join(" "),
            });
        }
    }
    out
}

/// The verbs an object word (`player.gold` -> `fn player.gold.<verb>`) may stand for, as
/// `uw_check` reads them (T-082).
const VERBS: [&str; 4] = ["get", "add", "remove", "set"];

/// One completion word: what is written, what it is and a one-line hint.
/// `table` is the raw atlas table of a game name (`parties`, ...); `None` for
/// word/field/keyword entries (serialized as JSON `null`).
pub(crate) struct Word {
    pub(crate) label: String,
    pub(crate) kind: &'static str,
    pub(crate) detail: String,
    pub(crate) table: Option<String>,
    /// For a game name, the written kind form of its kit reference (`party.town_6` for
    /// the game name `praven`): the spelling core code actually carries, which the bare
    /// game-name label alone never matches. `None` outside game names (and when the
    /// atlas entry has no id).
    pub(crate) reference: Option<String>,
}

/// The `--json` line for one word: `{"label","kind","detail","table"}` with
/// `table` the raw atlas table name or `null`.
fn word_json(word: &Word) -> String {
    serde_json::json!({
        "label": &word.label,
        "kind": word.kind,
        "detail": &word.detail,
        "table": word.table.as_deref(),
    })
    .to_string()
}

/// The kit's trap notes about `native` (L3k), for the editor hover.
fn trap_strs(native: &str) -> Vec<String> {
    if native.is_empty() {
        Vec::new()
    } else {
        crate::anlam::get().traps_of(native).iter().map(|t| format!("{} #{}: {}", t.file, t.number, t.summary)).collect()
    }
}

/// Every distinct operation behind a property, getter first (`agent.hit_points` ->
/// `agent_get_hit_points`, `agent_set_hit_points`): the `native` field keeps the first one for
/// older consumers, `natives` carries the whole pair.
fn natives_of(prop: &uw_core::lower::Property) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for step in prop.get.iter().chain(&prop.set).chain(&prop.cond).chain(&prop.run) {
        if !out.contains(&step.op) {
            out.push(step.op.clone());
        }
    }
    out
}

/// Splits an easy kit name at its first dot (`ca.strength` -> (`ca`, `strength`),
/// `agent.flag.override_all` -> (`agent`, `flag.override_all`), a bare name -> (`""`, name)).
fn split_easy(easy: &str) -> (String, String) {
    match easy.split_once('.') {
        Some((subject, name)) => (subject.to_owned(), name.to_owned()),
        None => (String::new(), easy.to_owned()),
    }
}

/// The written type of each std parameter (`a: number` -> `number`), `None` when the std source
/// writes no type: the `param_units` of a std word are the compiler's own types, as written.
fn std_param_units(params: &[String]) -> Vec<Option<String>> {
    params
        .iter()
        .map(|param| param.split_once(':').map(|(_, ty)| ty.trim().to_owned()).filter(|ty| !ty.is_empty()))
        .collect()
}

/// `uw words --core`: every word of the core language as JSON lines, for editors: the vocabulary the compiler
/// itself uses (kit words from `kit-meta/easy`, mechanism words from `kit-meta/core`), each with the kit's
/// notes (`kit-meta/easy/op-meanings.txt`), and the standard library's functions with their comments.
///
/// Every line carries the same widened schema (older fields keep their meaning and types):
/// `path`, `subject`, `name`, `params`, `uses`, `unit`, `set_unit` (the setter's unit when it has
/// its own), `vector`, `on_object`, `native` (the first operation), `natives` (all of them),
/// `param_units` (parallel to `params`: `int`/`text`/`fixed`/`id`/`position`, or the std source's
/// written type), `aliases`, `positions` (where the word may be written: its `uses`, `call` for
/// std words, `event` for hooks), `kit`, `note`, `long`, `traps`. Later sections add the words
/// positions the properties never covered: multi-result kit operations (`outputs`, `can_fail`),
/// engine hooks after `on game.` (`channels`), kit constants and kit slots as values — all of it
/// read from the kit data the compiler itself lowers with, never invented here.
fn core_words() -> ExitCode {
    let data = match uw_core::lower::CoreData::builtin() {
        Ok(data) => data,
        Err(err) => return crate::fail(&err.to_string()),
    };
    for prop in &data.properties {
        let head = prop.path.split('(').next().unwrap_or(&prop.path);
        let (subject, name) = head.rsplit_once('.').unwrap_or(("", head));
        let params: Vec<String> = prop
            .path
            .split_once('(')
            .and_then(|(_, inner)| inner.strip_suffix(')'))
            .map(|inner| inner.split(',').map(|p| p.trim().trim_matches(|c| c == '{' || c == '}').to_owned()).filter(|p| !p.is_empty()).collect())
            .unwrap_or_default();
        let mut uses = Vec::new();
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
        let steps = prop.get.iter().chain(&prop.set).chain(&prop.cond).chain(&prop.run);
        let on_object = steps.clone().any(|step| step.args.iter().any(|arg| arg == "{object}"));
        let native = steps.map(|step| step.op.clone()).next().unwrap_or_default();
        let (note, long) = (uw_core::lower::kit::op_note(&native).unwrap_or_default(), "");
        // The kit's trap notes about the operation (L3k), for the editor hover.
        let traps = trap_strs(&native);
        let positions: Vec<&str> = uses.clone();
        let param_units: Vec<&str> = params.iter().map(|param| uw_core::lower::kit::param_unit(param)).collect();
        println!(
            "{}",
            serde_json::json!({
                "path": prop.path, "subject": subject, "name": name, "params": params, "uses": uses,
                "unit": prop.unit, "set_unit": prop.set_unit, "vector": prop.vector, "on_object": on_object,
                "native": native, "natives": natives_of(prop), "param_units": param_units,
                "aliases": prop.aliases, "positions": positions,
                "kit": prop.kit, "note": note, "long": long, "traps": traps,
            })
        );
    }
    for function in std_functions() {
        let param_units = std_param_units(&function.params);
        println!(
            "{}",
            serde_json::json!({
                "path": function.path, "subject": function.module, "name": function.name,
                "params": function.params, "uses": ["std"], "unit": null, "set_unit": null, "vector": false, "on_object": false,
                "native": "", "natives": [], "param_units": param_units,
                "aliases": serde_json::json!({}), "positions": ["call"],
                "kit": false, "note": function.note, "long": "", "traps": [],
            })
        );
    }
    // Kit operations with several results (`scene.boundaries` gives a tuple): the compiler lowers
    // them by the kit's meaning data (`kit::multi_output_ops`), so they are words too — as values,
    // with every parameter, its kind and whether the operation can fail.
    for op in uw_core::lower::kit::multi_output_ops() {
        let (subject, name) = split_easy(&op.easy);
        let inputs: Vec<String> = op.inputs().map(|param| param.name.clone()).collect();
        let inner: Vec<String> = inputs.iter().map(|param| format!("{{{param}}}")).collect();
        let (note, long) = (uw_core::lower::kit::op_note(&op.native).unwrap_or_default(), "");
        let outputs: Vec<serde_json::Value> = op
            .params
            .iter()
            .map(|param| serde_json::json!({ "name": param.name, "kind": param.kind, "out": param.out }))
            .collect();
        let param_units: Vec<&str> = inputs.iter().map(|param| uw_core::lower::kit::param_unit(param)).collect();
        println!(
            "{}",
            serde_json::json!({
                "path": format!("{}({})", op.easy, inner.join(", ")), "subject": subject, "name": name,
                "params": inputs, "uses": ["value"], "unit": null, "set_unit": null, "vector": false,
                "on_object": false, "native": op.native, "natives": [op.native.clone()],
                "param_units": param_units, "aliases": serde_json::json!({}), "positions": ["value"],
                "kit": true, "note": note, "long": long, "traps": trap_strs(&op.native),
                "outputs": outputs, "can_fail": op.can_fail,
            })
        );
    }
    // Engine hooks after `on game.<name>`: the kit's hook scripts (`kit::engine_hooks`), the channels
    // the engine reads back, and how many parameters the kit's own comment names for the hook.
    let mut hooks: Vec<&uw_core::lower::kit::Hook> =
        uw_core::lower::kit::engine_hooks().iter().filter(|hook| hook.script.starts_with("game_")).collect();
    hooks.sort_by(|a, b| a.script.cmp(&b.script));
    for hook in hooks {
        let bare = hook.script.strip_prefix("game_").unwrap_or(&hook.script);
        let comment = hook.comment.join(" ");
        let count = (1..=16)
            .filter(|no| hook.param_kind(*no).is_some() || comment.contains(&format!("param{no}")) || comment.contains(&format!("arg{no}")))
            .max()
            .unwrap_or(0);
        let params: Vec<String> = (1..=count).map(|no| format!("param{no}")).collect();
        let param_units: Vec<Option<String>> = (1..=count)
            .map(|no| hook.param_kind(no).map(|kind| uw_core::lower::kit::param_unit(&format!("{kind}_id")).to_owned()))
            .collect();
        println!(
            "{}",
            serde_json::json!({
                "path": if params.is_empty() { format!("game.{bare}") } else { format!("game.{bare}({})", params.join(", ")) },
                "subject": "game", "name": bare,
                "params": params, "uses": ["event"], "unit": null, "set_unit": null, "vector": false,
                "on_object": false, "native": hook.script, "natives": [hook.script.clone()],
                "param_units": param_units, "aliases": serde_json::json!({}), "positions": ["event"],
                "kit": matches!(hook.source, uw_core::lower::kit::HookSource::Kit),
                "note": comment, "long": "", "traps": trap_strs(&hook.script), "channels": hook.channels,
            })
        );
    }
    // Kit constants by their easy names (`ca.strength`): values the compiler resolves against the
    // atlas. One line per easy name (the kit list repeats some), in easy-name order.
    let mut constants: Vec<(String, String)> =
        uw_core::lower::kit::kit_constant_names().into_iter().map(|(native, easy)| (easy, native)).collect();
    constants.sort();
    constants.dedup_by(|next, kept| next.0 == kept.0);
    for (easy, native) in &constants {
        let (subject, name) = split_easy(easy);
        println!(
            "{}",
            serde_json::json!({
                "path": easy, "subject": subject, "name": name,
                "params": [], "uses": ["value"], "unit": null, "set_unit": null, "vector": false,
                "on_object": false, "native": native, "natives": [native.clone()],
                "param_units": [], "aliases": serde_json::json!({}), "positions": ["value"],
                "kit": true, "note": "", "long": "", "traps": [],
            })
        );
    }
    // The kit's own slots of an object (`t.occupation` reads `slot_troop_occupation`, and writes
    // it): value/set words on the object, from the same slots list the compiler reads.
    let mut slots: Vec<(String, String)> = slot_list();
    slots.sort();
    slots.dedup_by(|next, kept| next.0 == kept.0);
    for (easy, native) in &slots {
        let (subject, name) = split_easy(easy);
        println!(
            "{}",
            serde_json::json!({
                "path": easy, "subject": subject, "name": name,
                "params": [], "uses": ["value"], "unit": null, "set_unit": null, "vector": false,
                "on_object": true, "native": native, "natives": [native.clone()],
                "param_units": [], "aliases": serde_json::json!({}), "positions": ["value", "set"],
                "kit": true, "note": "", "long": "", "traps": [],
            })
        );
    }
    ExitCode::SUCCESS
}

/// The kit's slot constants by their easy names (`troop.occupation` -> `slot_troop_occupation`),
/// from `kit-meta/easy/slots.json` — the same list `uw_core` compiles in for `kit_slot`.
fn slot_list() -> Vec<(String, String)> {
    #[derive(serde::Deserialize)]
    struct SlotEntry {
        easy: String,
        native: String,
    }
    const SLOTS_JSON: &str = include_str!("../../../kit-meta/easy/slots.json");
    serde_json::from_str::<Vec<SlotEntry>>(SLOTS_JSON)
        .map(|entries| entries.into_iter().map(|entry| (entry.easy, entry.native)).collect())
        .unwrap_or_default()
}

/// `uw words --editor-json`: one JSON document with everything an editor generator needs, all
/// read from the compiler's own data — never a list maintained in the editor or in a script:
/// - `keywords` / `keyword_details`: the closed parser contract (`kit-meta/core/words.toml`);
/// - `types`, `units`, `literals`, `operators`: the contract's `context_word` roles and `word` roles;
/// - `kinds`: the kit vocabulary's subjects and the record schemas' kind words;
/// - `text_keywords` / `record_kinds`: the words and the records of a `uw new <mod>` project's files;
/// - `pascal_keywords` / `pascal_kinds`: what such files add when they are Pascal;
/// - `constants` / `constant_details`: the kit's easy constants (`kit-meta/easy/constants.json`);
/// - `std_modules` / `std` / `std_details`: the standard library (`uw_core::lower::std_sources`).
fn editor_json() -> ExitCode {
    let contract = contract_words();
    let keywords = contract_names(&contract, "word", None);
    let keyword_details: Vec<serde_json::Value> = contract
        .iter()
        .filter(|word| word.table == "word")
        .map(|word| serde_json::json!({ "name": word.name, "role": word.role, "status": word.status }))
        .collect();
    let context_details: Vec<serde_json::Value> = contract
        .iter()
        .filter(|word| word.table == "context_word")
        .map(|word| serde_json::json!({ "name": word.name, "role": word.role }))
        .collect();
    let types = contract_names(&contract, "context_word", Some("type"));
    let units = contract_names(&contract, "context_word", Some("unit"));
    let literals = contract_names(&contract, "word", Some("literal"));
    let operators = contract_names(&contract, "word", Some("expr"));
    let kinds = editor_kinds();
    // `uw new <mod>` files: the words of the text, and what a record can be
    let mut text_keywords: Vec<&str> = uw_core::native::syntax::KEYWORDS_IN_USE.to_vec();
    text_keywords.extend(["backwards", "close", "delay", "every", "goto", "on", "once", "rearm", "reply", "say", "talk", "with"]);
    text_keywords.sort_unstable();
    let mut record_kinds: Vec<String> =
        crate::embedded_meta::load_builtin_schemas().unwrap_or_default().into_iter().map(|schema| schema.kind).filter(|kind| !kind.is_empty() && !matches!(kind.as_str(), "dialog" | "trigger" | "simple_trigger")).map(|kind| uw_decomp::project::kind_said(&kind).to_owned()).collect();
    record_kinds.sort();
    record_kinds.dedup();
    // the same in Pascal, with the cards that say more than one record
    let mut pascal_kinds: Vec<String> = record_kinds.iter().map(|kind| uw_core::pascal::camel(kind, false)).collect();
    pascal_kinds.extend(uw_decomp::project::cards::words().map(|kind| uw_core::pascal::camel(kind, false)));
    pascal_kinds.extend(["game", "talk"].map(str::to_owned));
    pascal_kinds.sort();
    pascal_kinds.dedup();
    let constants_info = constant_infos();
    let constants: Vec<&str> = constants_info.iter().map(|constant| constant.easy.as_str()).collect();
    let constant_details: Vec<serde_json::Value> = constants_info
        .iter()
        .map(|constant| {
            serde_json::json!({
                "easy": constant.easy, "native": constant.native,
                "kind": constant.kind, "family": constant.family,
            })
        })
        .collect();
    let mut functions = std_functions();
    functions.sort_by(|a, b| a.module.cmp(&b.module).then_with(|| a.name.cmp(&b.name)).then_with(|| a.path.cmp(&b.path)));
    let mut std_names: Vec<String> = functions.iter().map(|f| format!("{}.{}", f.module, f.name)).collect();
    std_names.sort();
    std_names.dedup();
    let std_details: Vec<serde_json::Value> = functions
        .iter()
        .map(|f| {
            serde_json::json!({
                "module": f.module, "name": f.name, "path": f.path,
                "params": f.params, "note": f.note,
            })
        })
        .collect();
    let mut std_modules: Vec<&str> = uw_core::lower::std_sources().iter().map(|(module, _)| *module).collect();
    std_modules.sort();
    std_modules.dedup();
    let document = serde_json::json!({
        "schema": 1,
        "source": "uw words --editor-json",
        "keywords": keywords,
        "keyword_details": keyword_details,
        "context_words": context_details,
        "types": types,
        "units": units,
        "literals": literals,
        "operators": operators,
        "kinds": kinds,
        "text_keywords": text_keywords,
        "record_kinds": record_kinds,
        "pascal_keywords": uw_core::pascal::RESERVED.iter().copied().chain(["array", "break", "card", "case", "downto", "exit", "extend", "hud", "record", "repeat", "type", "until", "while"]).collect::<Vec<_>>(),
        "pascal_kinds": pascal_kinds,
        "constants": constants,
        "constant_details": constant_details,
        "std_modules": std_modules,
        "std": std_names,
        "std_details": std_details,
    });
    match serde_json::to_string_pretty(&document) {
        Ok(text) => {
            println!("{text}");
            ExitCode::SUCCESS
        }
        Err(err) => crate::fail(&format!("could not write editor JSON: {err}")),
    }
}

pub fn cmd(args: &[String]) -> ExitCode {
    if args.iter().any(|arg| arg == "--core") {
        return core_words();
    }
    if args.iter().any(|arg| arg == "--editor-json") {
        return editor_json();
    }
    let mut json = false;
    let mut atlas = None;
    let mut dir = None;
    let mut query: Option<String> = None;
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--json" => json = true,
            "--atlas" => match it.next() {
                Some(path) => atlas = Some(PathBuf::from(path)),
                None => return crate::fail("--atlas needs a path"),
            },
            _ if dir.is_none() && std::path::Path::new(arg).is_dir() => dir = Some(PathBuf::from(arg)),
            _ if !arg.starts_with('-') => query = Some(query.map_or(arg.clone(), |said| format!("{said} {arg}"))),
            _ => return crate::fail(&format!("unexpected argument '{arg}'\n{USAGE}")),
        }
    }
    let dir = dir.unwrap_or_else(|| PathBuf::from("."));
    let dir = match crate::enter_home(&dir) {
        Ok(dir) => crate::near_project(dir),
        Err(message) => return crate::fail(&message),
    };
    let dir = dir.canonicalize().unwrap_or(dir);
    let mut words = match collect(&dir, atlas.clone()) {
        Ok(words) => words,
        Err(message) => return crate::fail(&message),
    };
    let mut out = String::new();
    if let Some(query) = &query {
        if !json {
            // `Player.gold.add` is how the older language says it
            words.retain(|word| word.kind == "name");
        }
        let bare = |text: &str| text.to_lowercase().replace(['_', ' '], "");
        let named = words.iter().any(|word| bare(&word.label).contains(&bare(query)));
        // a topic no name has: the names of what it is called here
        let parts: Vec<String> = if named || json { vec![bare(query)] } else { crate::examples::near(query) };
        words.retain(|word| if named || json { bare(&word.label).contains(&parts[0]) } else { uw_core::pascal::snake(&word.label).split('_').any(|part| parts.iter().any(|near| near == part)) });
        if !json {
            let found = match open_atlas(&dir, atlas) {
                Ok(atlas) => {
                    let exact = crate::uw_names::matching(&atlas, query);
                    let near = || parts.iter().flat_map(|part| crate::uw_names::matching(&atlas, part).into_iter().take(6)).collect();
                    if exact.is_empty() { near() } else { exact }
                }
                Err(message) => return crate::fail(&message),
            };
            let shown = crate::examples::shown(query, 3);
            if found.is_empty() && words.is_empty() && shown.is_empty() {
                return crate::fail(&format!("nothing here has to do with `{query}`; try another word for it"));
            }
            out.push_str(&shown);
            let mut seen = BTreeSet::new();
            for (name, what) in found.into_iter().filter(|(name, what)| seen.insert(format!("{name}{what}"))).take(MOST_WORDS) {
                out.push_str(&format!("{name:<44} {what}\n"));
            }
            let more = words.len().saturating_sub(MOST_WORDS);
            words.truncate(MOST_WORDS);
            for word in words.drain(..) {
                out.push_str(&format!("{:<44} {}\n", uw_core::pascal::camel(&word.label, true), word.detail.trim_start_matches("game name: ")));
            }
            if more > 0 {
                out.push_str(&format!("… {more} more names; say more of the name to see fewer\n"));
            }
        }
    }
    for word in &words {
        if json {
            out.push_str(&format!("{}\n", word_json(word)));
        } else {
            out.push_str(&format!("{:<28} {:<8} {}\n", word.label, word.kind, word.detail));
        }
    }
    // `uw words | head` closes the pipe before the end: nothing went wrong
    let _ = std::io::Write::write_all(&mut std::io::stdout().lock(), out.as_bytes());
    ExitCode::SUCCESS
}

fn open_atlas(dir: &Path, atlas: Option<PathBuf>) -> Result<Atlas, String> {
    let path = atlas
        .or_else(|| std::env::var_os("UW_ATLAS").map(PathBuf::from))
        .or_else(|| crate::build::find_up(dir, crate::ATLAS_REL))
        .or_else(crate::find_atlas)
        .ok_or_else(crate::no_atlas)?;
    Atlas::from_path(&path).map_err(|err| format!("{}: {err}", path.display()))
}

/// Every word of `dir`, in that order: game names, `fn` words, object fields, keywords.
pub(crate) fn collect(dir: &Path, atlas: Option<PathBuf>) -> Result<Vec<Word>, String> {
    let atlas = open_atlas(dir, atlas)?;
    let mut words = Vec::new();
    let mut seen = BTreeSet::new();

    for name in game_names(&atlas, dir)? {
        // The raw atlas table, from the same lookup the detail text uses:
        // the resolved entry's table, else the game name's own table.
        let (detail, table, reference) = match atlas.entry_by_id(&name.reference) {
            Some((resolved, entry)) => {
                let detail = match entry_hint(resolved, entry) {
                    Some(hint) => format!("game name: {hint} ({})", kind_of(resolved)),
                    None => format!("game name: {}", kind_of(resolved)),
                };
                let reference = entry.id.as_deref().map(|id| {
                    let bare = atlas
                        .tables
                        .get(resolved)
                        .and_then(|t| t.ref_tag.as_deref())
                        .and_then(|tag| id.strip_prefix(tag).and_then(|rest| rest.strip_prefix('_')))
                        .unwrap_or(id);
                    format!("{}.{}", kind_of(resolved), bare)
                });
                (detail, resolved.to_string(), reference)
            }
            None => (format!("game name: {}", kind_of(&name.table)), name.table.clone(), None),
        };
        push(
            &mut words,
            &mut seen,
            Word { label: name.name, kind: "name", detail, table: Some(table), reference },
        );
    }

    for name in fn_names(dir)? {
        push(
            &mut words,
            &mut seen,
            Word {
                label: name.clone(),
                kind: "word",
                detail: "a word of the standard library".into(),
                table: None,
                reference: None,
            },
        );
        if let Some(field) = object_field(&name) {
            push(
                &mut words,
                &mut seen,
                Word {
                    label: field.to_string(),
                    kind: "field",
                    detail: "a field (.get/.add/.remove/.set)".into(),
                    table: None,
                    reference: None,
                },
            );
        }
    }

    for keyword in contract_words().into_iter().filter(|word| word.table == "word") {
        let detail = if keyword.role.is_empty() {
            "keyword".to_owned()
        } else {
            format!("keyword ({})", keyword.role)
        };
        push(
            &mut words,
            &mut seen,
            Word {
                label: keyword.name,
                kind: "keyword",
                detail,
                table: None,
                reference: None,
            },
        );
    }
    Ok(words)
}

/// Adds `word` when its (kind, label) was not seen yet.
fn push(words: &mut Vec<Word>, seen: &mut BTreeSet<(String, String)>, word: Word) {
    if seen.insert((word.kind.to_string(), word.label.clone())) {
        words.push(word);
    }
}

/// The project's game names: its `names.uw` when it has one, otherwise the ones `uw new` derives.
/// The atlas must not have names installed yet (`names::parse` checks against the kit's own names).
fn game_names(atlas: &Atlas, dir: &Path) -> Result<Vec<uw_decomp::names::GameName>, String> {
    let path = dir.join(uw_decomp::names::FILE);
    if !path.is_file() {
        return Ok(uw_decomp::names::derive(atlas));
    }
    let text = std::fs::read_to_string(&path).map_err(|err| format!("{}: {err}", path.display()))?;
    uw_decomp::names::parse(atlas, &text).map_err(|errors| {
        errors.iter().map(|error| format!("{}: {error}", path.display())).collect::<Vec<_>>().join("\n")
    })
}

/// Every `fn` name of the nearest `lib` folder and of the project's `fns` folder, sorted.
fn fn_names(dir: &Path) -> Result<Vec<String>, String> {
    let mut entries: Vec<(PathBuf, bool)> =
        crate::build::lib_files(dir)?.into_iter().map(|path| (path, true)).collect();
    let words = dir.join("fns");
    if words.is_dir() {
        let mut paths: Vec<PathBuf> = std::fs::read_dir(&words)
            .map_err(|err| format!("{}: {err}", words.display()))?
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| path.extension().is_some_and(|ext| ext == "uw"))
            .collect();
        paths.sort();
        entries.extend(paths.into_iter().map(|path| (path, true)));
    }
    let mut names = Vec::new();
    for source in crate::build::parse_sources(&entries)? {
        for item in &source.tree.items {
            if let uw_syntax::Item::Fn { name, .. } = item {
                names.push(name.text.clone());
            }
        }
    }
    names.sort();
    names.dedup();
    Ok(names)
}

/// `player.gold.get` -> `player.gold`: the object word whose verb fn this is. `None` when the last
/// part is not one of [`VERBS`] or what remains is not a dotted word (`player.gold` itself).
fn object_field(name: &str) -> Option<&str> {
    let (field, verb) = name.rsplit_once('.')?;
    (field.contains('.') && VERBS.contains(&verb)).then_some(field)
}

#[cfg(test)]
mod tests {
    use super::{natives_of, object_field, slot_list, split_easy, std_param_units, word_json, Word};

    #[test]
    fn an_object_field_is_the_fn_name_without_its_verb() {
        assert_eq!(object_field("player.gold.get"), Some("player.gold"));
        assert_eq!(object_field("player.gold.remove"), Some("player.gold"));
        assert_eq!(object_field("player.gold"), None);
        assert_eq!(object_field("say"), None);
        assert_eq!(object_field("thing.get"), None);
    }

    #[test]
    fn json_carries_the_raw_table_for_a_game_name_and_null_elsewhere() {
        let named = Word {
            label: "praven".into(),
            kind: "name",
            detail: "game name: Praven (party)".into(),
            table: Some("parties".into()),
            reference: Some("party.town_6".into()),
        };
        let parsed: serde_json::Value = serde_json::from_str(&word_json(&named)).expect("json line");
        assert_eq!(parsed["label"], "praven");
        assert_eq!(parsed["kind"], "name");
        assert_eq!(parsed["table"], "parties");

        let word = Word {
            label: "shout".into(),
            kind: "word",
            detail: "a word of the standard library".into(),
            table: None,
            reference: None,
        };
        let parsed: serde_json::Value = serde_json::from_str(&word_json(&word)).expect("json line");
        assert_eq!(parsed["label"], "shout");
        assert!(parsed["table"].is_null(), "{parsed}");
    }

    #[test]
    fn an_easy_name_splits_at_its_first_dot() {
        assert_eq!(split_easy("ca.strength"), ("ca".into(), "strength".into()));
        assert_eq!(split_easy("agent.flag.override_all"), ("agent".into(), "flag.override_all".into()));
        assert_eq!(split_easy("count_max"), ("".into(), "count_max".into()));
    }

    #[test]
    fn a_std_parameter_unit_is_its_written_type_or_none() {
        let params = vec!["a: number".to_owned(), "x".to_owned(), "fill: ui".to_owned()];
        assert_eq!(std_param_units(&params), vec![Some("number".into()), None, Some("ui".into())]);
    }

    #[test]
    fn a_property_carries_every_distinct_operation_getter_first() {
        let step = |op: &str| uw_core::lower::Step { op: op.into(), args: Vec::new() };
        let prop = uw_core::lower::Property {
            path: "agent.hit_points".into(),
            unit: None,
            set_unit: None,
            get: vec![step("agent_get_hit_points")],
            set: vec![step("agent_set_hit_points")],
            cond: vec![step("agent_get_hit_points")],
            run: Vec::new(),
            aliases: Default::default(),
            vector: false,
            kit: true,
        };
        assert_eq!(natives_of(&prop), ["agent_get_hit_points", "agent_set_hit_points"]);
    }

    #[test]
    fn the_kit_slot_list_reads_the_compiled_slots_file() {
        let slots = slot_list();
        assert!(!slots.is_empty(), "slots.json gives the kit slots");
        assert!(
            slots.iter().any(|(easy, native)| easy == "troop.occupation" && native == "slot_troop_occupation"),
            "troop.occupation is the kit's slot_troop_occupation"
        );
    }
}

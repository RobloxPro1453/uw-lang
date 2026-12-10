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

const USAGE: &str = "usage:
  uw words [folder] [--json] [--atlas <atlas.json>]
      list every name a .uw file may use, one per line;
      --json: {\"label\":\"praven\",\"kind\":\"name|word|field|keyword\",\"detail\":\"…\", \"table\":\"parties\"|null}
      table: the raw atlas table of a game name (parties, ...); null for word/field/keyword";

/// The language keywords (`uw_syntax` and the TextMate grammar) with a one-line Turkish hint.
const KEYWORDS: &[(&str, &str)] = &[
    ("mod", "modun adını yazar"),
    ("override", "var olan bir kaydı değiştirir"),
    ("new", "yeni bir kayıt (örneğin menü) tanımlar"),
    ("troop", "asker kaydı; `like` ile Native askerini kopyalar"),
    ("town", "şehir kaydı; `like` ile Native şehrini kopyalar"),
    ("castle", "kale kaydı; `like` ile Native kalesini kopyalar"),
    ("village", "köy kaydı; `like` ile Native köyünü kopyalar"),
    ("party", "parti kaydı; `like` ile Native partisini kopyalar"),
    ("like", "kopyalanacak Native kaydını gösterir"),
    ("on", "bir olay işleyicisi açar (`on game.start`)"),
    ("fn", "kendi komutunuzu tanımlar"),
    ("save", "kayıtlı oyunda yaşayan bir `$global` tanımlar"),
    ("every", "her N saatte çalışan basit tetikleyici yazar"),
    ("if", "koşullu blok"),
    ("else", "koşulun öbür kolu"),
    ("for", "bir aralıkta/listede döngü kurar"),
    ("in", "`for` döngüsünde aralığı/listeyi verir"),
    ("require", "koşul sağlanmazsa bloğu durdurur"),
    ("attempt", "kolları sırayla dener (try/else_try)"),
    ("option", "menüye bir seçenek ekler"),
    ("when", "seçeneğin ne zaman görüneceği"),
    ("after", "seçeneği başka bir seçenekten sonra yerleştirir"),
    ("before", "seçeneği başka bir seçenekten önce yerleştirir"),
    ("text", "menü metni satırı"),
    ("change", "var olan bir seçeneği değiştirir"),
    ("remove", "var olan bir seçeneği kaldırır"),
    ("do", "menü seçeneğinin yapılacak işi"),
];

/// The verbs an object word (`player.gold` -> `fn player.gold.<verb>`) may stand for, as
/// `uw_check` reads them (T-082).
const VERBS: [&str; 4] = ["get", "add", "remove", "set"];

/// One completion word: what is written, what it is and a one-line hint.
/// `table` is the raw atlas table of a game name (`parties`, ...); `None` for
/// word/field/keyword entries (serialized as JSON `null`).
struct Word {
    label: String,
    kind: &'static str,
    detail: String,
    table: Option<String>,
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

/// `uw words --core`: every word of the core language as JSON lines, for editors: the vocabulary the compiler
/// itself uses (kit words from `kit-meta/easy`, mechanism words from `kit-meta/core`), each with the kit's
/// Turkish notes (`kit-meta/aciklama`), and the standard library's functions with their comments.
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
        let (note, long) = uw_core::lower::kit::op_doc(&native).unwrap_or(("", ""));
        // The kit's trap notes about the operation (L3k), for the editor hover.
        let traps: Vec<String> = if native.is_empty() {
            Vec::new()
        } else {
            crate::anlam::get().traps_of(&native).iter().map(|t| format!("{} #{}: {}", t.file, t.number, t.summary)).collect()
        };
        println!(
            "{}",
            serde_json::json!({
                "path": prop.path, "subject": subject, "name": name, "params": params, "uses": uses,
                "unit": prop.unit, "vector": prop.vector, "on_object": on_object, "native": native,
                "kit": prop.kit, "note": note, "long": long, "traps": traps,
            })
        );
    }
    for (feature, text) in uw_core::lower::std_sources() {
        let lines: Vec<&str> = text.lines().collect();
        for (index, line) in lines.iter().enumerate() {
            let Some(rest) = line.trim_start().strip_prefix("fn ") else { continue };
            let name = rest.split('(').next().unwrap_or_default().trim();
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
            println!(
                "{}",
                serde_json::json!({
                    "path": format!("{feature}.{name}({})", params.join(", ")), "subject": feature, "name": name,
                    "params": params, "uses": ["std"], "unit": null, "vector": false, "on_object": false,
                    "native": "", "kit": false, "note": comment.join(" "), "long": "",
                })
            );
        }
    }
    ExitCode::SUCCESS
}

pub fn cmd(args: &[String]) -> ExitCode {
    if args.iter().any(|arg| arg == "--core") {
        return core_words();
    }
    let mut json = false;
    let mut atlas = None;
    let mut dir = None;
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--json" => json = true,
            "--atlas" => match it.next() {
                Some(path) => atlas = Some(PathBuf::from(path)),
                None => return crate::fail("--atlas needs a path"),
            },
            _ if dir.is_none() => dir = Some(PathBuf::from(arg)),
            _ => return crate::fail(&format!("unexpected argument '{arg}'\n{USAGE}")),
        }
    }
    let dir = dir.unwrap_or_else(|| PathBuf::from("."));
    let dir = match crate::enter_home(&dir) {
        Ok(dir) => dir,
        Err(message) => return crate::fail(&message),
    };
    let dir = dir.canonicalize().unwrap_or(dir);
    let words = match collect(&dir, atlas) {
        Ok(words) => words,
        Err(message) => return crate::fail(&message),
    };
    for word in &words {
        if json {
            println!("{}", word_json(word));
        } else {
            println!("{:<28} {:<8} {}", word.label, word.kind, word.detail);
        }
    }
    ExitCode::SUCCESS
}

/// Every word of `dir`, in that order: game names, `fn` words, object fields, keywords.
fn collect(dir: &Path, atlas: Option<PathBuf>) -> Result<Vec<Word>, String> {
    let path = atlas
        .or_else(|| std::env::var_os("UW_ATLAS").map(PathBuf::from))
        .or_else(|| crate::build::find_up(dir, crate::ATLAS_REL))
        .ok_or_else(|| {
            format!(
                "no atlas found ({ATLAS_REL} in this or a parent folder); \
                 build it as described in docs/DEVELOPMENT.md (Atlas)",
                ATLAS_REL = crate::ATLAS_REL
            )
        })?;
    let atlas = Atlas::from_path(&path).map_err(|err| format!("{}: {err}", path.display()))?;
    let mut words = Vec::new();
    let mut seen = BTreeSet::new();

    for name in game_names(&atlas, dir)? {
        // The raw atlas table, from the same lookup the detail text uses:
        // the resolved entry's table, else the game name's own table.
        let (detail, table) = match atlas.entry_by_id(&name.reference) {
            Some((resolved, entry)) => {
                let detail = match entry_hint(resolved, entry) {
                    Some(hint) => format!("oyun adı: {hint} ({})", kind_of(resolved)),
                    None => format!("oyun adı: {}", kind_of(resolved)),
                };
                (detail, resolved.to_string())
            }
            None => (format!("oyun adı: {}", kind_of(&name.table)), name.table.clone()),
        };
        push(&mut words, &mut seen, Word { label: name.name, kind: "name", detail, table: Some(table) });
    }

    for name in fn_names(dir)? {
        push(
            &mut words,
            &mut seen,
            Word { label: name.clone(), kind: "word", detail: "kendi `fn` kelimeniz".into(), table: None },
        );
        if let Some(field) = object_field(&name) {
            push(
                &mut words,
                &mut seen,
                Word {
                    label: field.to_string(),
                    kind: "field",
                    detail: "nesne alanı (.get/.add/.remove/.set)".into(),
                    table: None,
                },
            );
        }
    }

    for (label, detail) in KEYWORDS {
        push(&mut words, &mut seen, Word { label: (*label).into(), kind: "keyword", detail: (*detail).into(), table: None });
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
    use super::{object_field, word_json, Word};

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
            detail: "oyun adı: Praven (party)".into(),
            table: Some("parties".into()),
        };
        let parsed: serde_json::Value = serde_json::from_str(&word_json(&named)).expect("json line");
        assert_eq!(parsed["label"], "praven");
        assert_eq!(parsed["kind"], "name");
        assert_eq!(parsed["table"], "parties");

        let word = Word { label: "shout".into(), kind: "word", detail: "kendi `fn` kelimeniz".into(), table: None };
        let parsed: serde_json::Value = serde_json::from_str(&word_json(&word)).expect("json line");
        assert_eq!(parsed["label"], "shout");
        assert!(parsed["table"].is_null(), "{parsed}");
    }
}

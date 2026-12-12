//! Modules and their names (DIL_V1 §9, ROADMAP C1.2-C1.3): checks made over all built files at once, before
//! lowering.
//!
//! - **Clashing names.** A file's engine names are `uw_<module>_<name>` (`<module>` is `File::module`, its module
//!   path: `features/sistemler/stamina.uw` → `uw_sistemler_stamina_drain`; code names the file by its file name,
//!   `stamina.drain()`). Two different modules can
//!   still give one engine name (`a_b` + `c` and `a` + `b_c` are both `uw_a_b_c`); that is an error naming both
//!   places, as is an `import … as y` whose `y` is already another module's name or a name of the same file.
//! - **Privacy (K12).** A top-level name that starts with `_` belongs to its file: `other._x` from another file
//!   is an error with a hint.

use std::collections::BTreeMap;

use crate::ast::{File, Item};
use crate::lex::{lex, Tok};
use crate::Error;

/// Every clash and private access in `files` (the files the build uses), in file order.
pub fn check(files: &[File]) -> Vec<Error> {
    let mut errors = Vec::new();
    let modules: BTreeMap<&str, &File> = files.iter().map(|file| (file.feature.as_str(), file)).collect();
    // engine names, per table, to the place that made them
    let mut engine: BTreeMap<(&str, String), (&File, &str, u32)> = BTreeMap::new();
    for file in files {
        for (table, name, line) in top_names(file) {
            // no engine name of its own: a constant, an inline function (written into each call), an object field
            // (`var agent.x`, a slot); a class's is `uwclass_<module>_<length><name>`, which cannot clash
            if matches!(table, "const" | "class" | "inline" | "field") {
                continue;
            }
            let made = format!("uw_{}_{}", file.module, name);
            match engine.get(&(table, made.clone())) {
                Some(&(other, other_name, other_line)) if other.feature != file.feature || other_name != name => {
                    errors.push(Error { code: "",
                        file: file.feature.clone(),
                        line,
                        message: format!(
                            "`{name}` here and `{other_name}` in {}:{other_line} both become the engine name `{made}`; rename one of them",
                            other.path
                        ),
                        span: None,
                    });
                }
                Some(_) => {}
                None => {
                    engine.insert((table, made), (file, name, line));
                }
            }
        }
    }
    for file in files {
        let (toks, ..) = lex(&file.path, &file.source);
        let own: BTreeMap<&str, u32> = top_names(file).into_iter().map(|(_, name, line)| (name, line)).collect();
        // `import a.b as y`: y → the module it names
        let mut aliases: BTreeMap<String, String> = BTreeMap::new();
        let mut i = 0;
        while i < toks.len() {
            if matches!(&toks[i].tok, Tok::Word(w) if w == "import") && (i == 0 || matches!(toks[i - 1].tok, Tok::Newline)) {
                let mut j = i + 1;
                let mut last = None;
                while let Some(Tok::Word(part)) = toks.get(j).map(|t| &t.tok) {
                    if part == "as" && last.is_some() {
                        break;
                    }
                    last = Some(part.clone());
                    j += 1;
                    if !matches!(toks.get(j).map(|t| &t.tok), Some(Tok::Dot)) {
                        break;
                    }
                    j += 1;
                }
                let line = toks[i].span.line;
                if let (Some(target), Some(Tok::Word(as_word)), Some(alias_tok)) =
                    (last, toks.get(j).map(|t| &t.tok), toks.get(j + 1))
                {
                    if let (true, Tok::Word(alias)) = (as_word == "as", &alias_tok.tok) {
                        let span = Some((alias_tok.span.start, alias_tok.span.end));
                        if let Some(other) = modules.get(alias.as_str()).filter(|other| other.feature != target) {
                            errors.push(Error { code: "",
                                file: file.feature.clone(),
                                line,
                                message: format!(
                                    "`{alias}` is already the name of {}: `{alias}.x` would not say which one; pick another short name after `as`",
                                    other.path
                                ),
                                span,
                            });
                        } else if let Some(own_line) = own.get(alias.as_str()) {
                            errors.push(Error { code: "",
                                file: file.feature.clone(),
                                line,
                                message: format!(
                                    "`{alias}` is already a name of this file ({}:{own_line}); pick another short name after `as`",
                                    file.path
                                ),
                                span,
                            });
                        }
                        aliases.insert(alias.clone(), target);
                    }
                }
                i = j;
                continue;
            }
            i += 1;
        }
        // `other._x`: a file's own name used from another file
        for (index, w) in toks.windows(3).enumerate() {
            let (Tok::Word(head), Tok::Dot, Tok::Word(name)) = (&w[0].tok, &w[1].tok, &w[2].tok) else { continue };
            // `a.b._c` is a field of something, not a module's name
            if !name.starts_with('_') || (index > 0 && matches!(toks[index - 1].tok, Tok::Dot)) {
                continue;
            }
            let target = aliases.get(head).map_or(head.as_str(), String::as_str);
            if target == file.feature {
                continue;
            }
            let Some(owner) = modules.get(target) else { continue };
            if let Some((_, _, line)) = top_names(owner).into_iter().find(|(_, n, _)| *n == name) {
                errors.push(Error { code: "",
                    file: file.feature.clone(),
                    line: w[0].span.line,
                    message: format!(
                        "`{name}` is private to {} (a name starting with `_` is used only in its own file; {}:{line})\n  remove the `_` there to use it from other files",
                        owner.path, owner.path
                    ),
                    span: Some((w[0].span.start, w[2].span.end)),
                });
            }
        }
    }
    errors
}

/// A file's top-level names that become engine names, with the table they go to and their line.
fn top_names(file: &File) -> Vec<(&'static str, &str, u32)> {
    let mut names = Vec::new();
    for item in &file.items {
        let (table, ident) = match item {
            Item::Fn { name, inline, .. } => (if *inline { "inline" } else { "script" }, name),
            // an event is a script too (lower/events.rs)
            Item::Event { name, .. } => ("script", name),
            Item::Var(decl) => (if decl.kind.is_some() { "field" } else { "global" }, &decl.name),
            Item::Const { name, .. } => ("const", name),
            Item::Menu { name, .. } => ("menu", name),
            Item::Screen { name, .. } => ("screen", name),
            Item::Class { name, .. } => ("class", name),
            _ => continue,
        };
        names.push((table, ident.text.as_str(), ident.span.line));
    }
    names
}

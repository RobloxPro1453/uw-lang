//! Modules and their names (DIL_V1 §9, ROADMAP C1.2-C1.3): checks made over all built files at once, before
//! lowering.
//!
//! - **Clashing names.** A file's engine names are `uw_<module>_<name>` (`<module>` is `File::module`, its module
//!   path: `features/sistemler/stamina.uw` → `uw_sistemler_stamina_drain`; code names the file by its file name,
//!   `stamina.drain()`). Two different modules can
//!   still give one engine name (`a_b` + `c` and `a` + `b_c` are both `uw_a_b_c`); that is an error naming both
//!   places, as is an import's bound name (`import … as y`, or the path's last part) that is already another
//!   module's name or a name of the same file.
//! - **Privacy (K12).** A top-level name that starts with `_` belongs to its file: `other._x` from another file
//!   is an error with a hint. `other` may be an import's bound name (`as x`, or the path's last part),
//!   resolved through `File::bindings`.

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
        // `import a.b as y`: y is another name for the imported file.
        for import in &file.imports {
            let Some(alias) = &import.alias else { continue };
            let target = file
                .bindings
                .get(alias.text.as_str())
                .cloned()
                .unwrap_or_else(|| {
                    import
                        .path
                        .parts
                        .last()
                        .map(|part| part.text.clone())
                        .unwrap_or_default()
                });
            let line = import.path.span.line;
            let span = Some((alias.span.start, alias.span.end));
            if let Some(other) = modules
                .get(alias.text.as_str())
                .filter(|other| other.feature != target)
            {
                errors.push(Error { code: "",
                    file: file.feature.clone(),
                    line,
                    message: format!(
                        "`{}` is already the name of {}: `{}.x` would not say which one; pick another short name after `as`",
                        alias.text, other.path, alias.text
                    ),
                    span,
                });
            } else if let Some(own_line) = own.get(alias.text.as_str()) {
                errors.push(Error { code: "",
                    file: file.feature.clone(),
                    line,
                    message: format!(
                        "`{}` is already a name of this file ({}:{own_line}); pick another short name after `as`",
                        alias.text, file.path
                    ),
                    span,
                });
            }
        }
        // `other._x`: a file's own name used from another file
        for (index, w) in toks.windows(3).enumerate() {
            let (Tok::Word(head), Tok::Dot, Tok::Word(name)) = (&w[0].tok, &w[1].tok, &w[2].tok) else { continue };
            // `a.b._c` is a field of something, not a module's name
            if !name.starts_with('_') || (index > 0 && matches!(toks[index - 1].tok, Tok::Dot)) {
                continue;
            }
            let target = file
                .bindings
                .get(head.as_str())
                .map(String::as_str)
                .unwrap_or(head.as_str());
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse;

    #[test]
    fn a_private_name_stays_private_through_an_as_alias() {
        let owner = parse("b", "b.uw", "var _gizli = 1\n").expect("owner parses");
        let user = parse(
            "main",
            "main.uw",
            "import a.b as k\nvar x = k._gizli\n",
        )
        .expect("user parses");
        assert_eq!(user.bindings.get("k").map(String::as_str), Some("b"));
        let errors = check(&[user, owner]);
        assert_eq!(errors.len(), 1, "{errors:?}");
        let error = &errors[0];
        assert_eq!(error.file, "main");
        assert_eq!(error.line, 2);
        assert!(
            error.message.contains("`_gizli` is private to b.uw"),
            "{}",
            error.message
        );
        assert!(
            error.message.contains("remove the `_` there to use it from other files"),
            "{}",
            error.message
        );
    }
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

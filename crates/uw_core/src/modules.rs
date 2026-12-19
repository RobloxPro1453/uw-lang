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

use crate::ast::{Block, Expr, File, Item, Path, Stmt, Wait};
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
    check_let_names(files, &mut errors);
    errors
}


/// C4.3 / K10 and the let/var mix (KUCUK 1), checked once for all files before lowering: a
/// top-level `let` is a live read-only name, so no statement may assign it (through its own file
/// or an import's bound name), and a `var` of the same name in its file is a name clash worth a
/// clear message instead of silent shadowing. Doing this here means lowering stops before the
/// generic `unknown place` from `place_set` can pile a second error onto the same line.
fn check_let_names(files: &[File], errors: &mut Vec<Error>) {
    let mut live: std::collections::BTreeSet<(String, String)> = std::collections::BTreeSet::new();
    for file in files {
        for item in &file.items {
            if let Item::Const { name, live: true, .. } = item {
                live.insert((file.feature.clone(), name.text.clone()));
            }
        }
    }
    if live.is_empty() {
        return;
    }
    for file in files {
        for item in &file.items {
            if let Item::Var(decl) = item {
                if decl.kind.is_none() && live.contains(&(file.feature.clone(), decl.name.text.clone())) {
                    errors.push(Error {
                        code: "",
                        file: file.feature.clone(),
                        line: decl.span.line,
                        message: format!(
                            "`{0}` is declared twice: a top-level `let` is a live read-only name, while `var {0}` would be a stored variable of the same name\n  help: keep one - use `var {0} = ...` at the top level if it should be saved and changed, or a local `let` inside a function",
                            decl.name.text
                        ),
                        span: Some((decl.span.start, decl.span.end)),
                    });
                }
            }
            let mut scopes: Vec<std::collections::BTreeSet<String>> = vec![std::collections::BTreeSet::new()];
            walk_item_assignments(file, item, &live, &mut scopes, errors);
        }
    }
}

fn shadowed(scopes: &[std::collections::BTreeSet<String>], name: &str) -> bool {
    scopes.iter().any(|scope| scope.contains(name))
}

fn report_let_place(
    file: &File,
    place: &Path,
    live: &std::collections::BTreeSet<(String, String)>,
    scopes: &[std::collections::BTreeSet<String>],
    errors: &mut Vec<Error>,
) {
    let parts: Vec<&str> = place.parts.iter().map(|p| p.text.as_str()).collect();
    let target = match parts.as_slice() {
        [name] if !shadowed(scopes, name) => Some((file.feature.clone(), (*name).to_owned())),
        [head, name] => {
            let feature = file.bindings.get(*head).cloned().unwrap_or_else(|| (*head).to_owned());
            Some((feature, (*name).to_owned()))
        }
        _ => None,
    };
    if let Some(key) = target {
        if live.contains(&key) {
            let shown = if key.0 == file.feature {
                parts.last().copied().unwrap_or("").to_owned()
            } else {
                parts.join(".")
            };
            errors.push(Error {
                code: "",
                file: file.feature.clone(),
                line: place.span.line,
                message: format!(
                    "`{shown}` is a top-level `let` (a live, read-only name): it cannot be assigned\n  help: declare it with `var {shown} = ...` at the top level if it should be stored and changed, or use a local `let` inside a function for a local copy"
                ),
                span: Some((place.span.start, place.span.end)),
            });
        }
    }
}

fn walk_expr_assignments(
    file: &File,
    expr: &Expr,
    live: &std::collections::BTreeSet<(String, String)>,
    scopes: &mut Vec<std::collections::BTreeSet<String>>,
    errors: &mut Vec<Error>,
) {
    fn visit(file: &File, e: &Expr, live: &std::collections::BTreeSet<(String, String)>, scopes: &mut Vec<std::collections::BTreeSet<String>>, errors: &mut Vec<Error>) {
        match e {
            Expr::Number { .. } | Expr::Percent { .. } | Expr::Rate { .. } | Expr::Duration { .. }
            | Expr::Color { .. } | Expr::Bool { .. } | Expr::Path(_) => {}
            Expr::Text { parts, .. } => {
                for part in parts {
                    if let crate::ast::TextPart::Expr(inner) = part {
                        visit(file, inner, live, scopes, errors);
                    }
                }
            }
            Expr::Tuple { items, .. } => items.iter().for_each(|i| visit(file, i, live, scopes, errors)),
            Expr::Record { fields, .. } => fields.iter().for_each(|(_, v)| visit(file, v, live, scopes, errors)),
            Expr::Call(call) | Expr::Start { call, .. } | Expr::Wait { call, .. } => {
                call.args.iter().for_each(|a| visit(file, a, live, scopes, errors))
            }
            Expr::Index { index, .. } => visit(file, index, live, scopes, errors),
            Expr::Unary { expr, .. } => visit(file, expr, live, scopes, errors),
            Expr::Binary { left, right, .. } => {
                visit(file, left, live, scopes, errors);
                visit(file, right, live, scopes, errors);
            }
            Expr::Aggregate { value, iter, filter, .. } => {
                if let Some(v) = value { visit(file, v, live, scopes, errors); }
                visit(file, iter, live, scopes, errors);
                if let Some(f) = filter { visit(file, f, live, scopes, errors); }
            }
            Expr::After { delay, body, .. } => {
                visit(file, delay, live, scopes, errors);
                walk_block_assignments(file, body, live, scopes, errors);
            }
        }
    }
    visit(file, expr, live, scopes, errors);
}

fn walk_block_assignments(
    file: &File,
    block: &Block,
    live: &std::collections::BTreeSet<(String, String)>,
    scopes: &mut Vec<std::collections::BTreeSet<String>>,
    errors: &mut Vec<Error>,
) {
    scopes.push(std::collections::BTreeSet::new());
    walk_stmts_assignments(file, block, live, scopes, errors);
    scopes.pop();
}

fn walk_stmts_assignments(
    file: &File,
    block: &Block,
    live: &std::collections::BTreeSet<(String, String)>,
    scopes: &mut Vec<std::collections::BTreeSet<String>>,
    errors: &mut Vec<Error>,
) {
    for stmt in block {
        match stmt {
            Stmt::Let { name, value, .. } => {
                walk_expr_assignments(file, value, live, scopes, errors);
                scopes.last_mut().unwrap().insert(name.text.clone());
            }
            Stmt::LetTuple { names, value, .. } => {
                walk_expr_assignments(file, value, live, scopes, errors);
                for name in names { scopes.last_mut().unwrap().insert(name.text.clone()); }
            }
            Stmt::LetList { name, ty, init, .. } => {
                if let Some(size) = &ty.size { walk_expr_assignments(file, size, live, scopes, errors); }
                if let Some(max) = &ty.max { walk_expr_assignments(file, max, live, scopes, errors); }
                if let Some(init) = init { walk_expr_assignments(file, init, live, scopes, errors); }
                scopes.last_mut().unwrap().insert(name.text.clone());
            }
            Stmt::Assign { place, value, .. } => {
                report_let_place(file, place, live, scopes, errors);
                walk_expr_assignments(file, value, live, scopes, errors);
            }
            Stmt::SetIndex { list, index, value, .. } => {
                report_let_place(file, list, live, scopes, errors);
                walk_expr_assignments(file, index, live, scopes, errors);
                walk_expr_assignments(file, value, live, scopes, errors);
            }
            Stmt::Call(call) | Stmt::Start { call, .. } | Stmt::Emit { call, .. } => {
                for arg in &call.args { walk_expr_assignments(file, arg, live, scopes, errors); }
            }
            Stmt::If { cond, then, otherwise, .. } => {
                walk_expr_assignments(file, cond, live, scopes, errors);
                walk_block_assignments(file, then, live, scopes, errors);
                if let Some(otherwise) = otherwise {
                    walk_block_assignments(file, otherwise, live, scopes, errors);
                }
            }
            Stmt::For { var, iter, filter, body, .. } => {
                walk_expr_assignments(file, iter, live, scopes, errors);
                if let Some(filter) = filter { walk_expr_assignments(file, filter, live, scopes, errors); }
                scopes.push(std::collections::BTreeSet::from([var.text.clone()]));
                walk_stmts_assignments(file, body, live, scopes, errors);
                scopes.pop();
            }
            Stmt::While { cond, max, body, .. } => {
                walk_expr_assignments(file, cond, live, scopes, errors);
                if let Some(max) = max { walk_expr_assignments(file, max, live, scopes, errors); }
                walk_block_assignments(file, body, live, scopes, errors);
            }
            Stmt::Attempt { arms, .. } => {
                for arm in arms { walk_block_assignments(file, arm, live, scopes, errors); }
            }
            Stmt::After { delay, body, .. } => {
                walk_expr_assignments(file, delay, live, scopes, errors);
                walk_block_assignments(file, body, live, scopes, errors);
            }
            Stmt::Return { value: Some(value), .. } | Stmt::Require { cond: value, .. } => {
                walk_expr_assignments(file, value, live, scopes, errors);
            }
            Stmt::Wait { what, .. } => match what {
                Wait::Time(e) | Wait::Until(e) => walk_expr_assignments(file, e, live, scopes, errors),
                Wait::On { call, when } => {
                    for arg in &call.args { walk_expr_assignments(file, arg, live, scopes, errors); }
                    if let Some(when) = when { walk_expr_assignments(file, when, live, scopes, errors); }
                }
            },
            Stmt::Ms { ops, .. } => {
                for op in ops {
                    for arg in &op.args {
                        if let crate::ast::MsArg::Expr(e) = arg {
                            walk_expr_assignments(file, e, live, scopes, errors);
                        }
                    }
                }
            }
            Stmt::Break { .. } | Stmt::Continue { .. } | Stmt::Cancel { .. } | Stmt::Return { value: None, .. } => {}
        }
    }
}

fn walk_item_assignments(
    file: &File,
    item: &Item,
    live: &std::collections::BTreeSet<(String, String)>,
    scopes: &mut Vec<std::collections::BTreeSet<String>>,
    errors: &mut Vec<Error>,
) {
    match item {
        Item::Fn { params, body, .. } => {
            scopes.push(params.iter().map(|p| p.text.clone()).collect());
            walk_block_assignments(file, body, live, scopes, errors);
            scopes.pop();
        }
        Item::On { bound, more, body, .. } => {
            let mut scope: std::collections::BTreeSet<String> = bound.iter().map(|b| b.text.clone()).collect();
            scope.extend(more.iter().map(|(b, _)| b.text.clone()));
            scopes.push(scope);
            walk_block_assignments(file, body, live, scopes, errors);
            scopes.pop();
        }
        Item::Every { body, .. } => walk_block_assignments(file, body, live, scopes, errors),
        Item::Screen { handlers, .. } | Item::Menu { handlers, .. } => {
            for handler in handlers {
                let mut scope = std::collections::BTreeSet::new();
                if let Some(bound) = &handler.bound { scope.insert(bound.text.clone()); }
                scopes.push(scope);
                walk_block_assignments(file, &handler.body, live, scopes, errors);
                scopes.pop();
            }
        }
        Item::Extend { options, .. } => {
            for option in options {
                walk_block_assignments(file, &option.body, live, scopes, errors);
            }
        }
        Item::Talk { body, .. } => walk_block_assignments(file, body, live, scopes, errors),
        Item::NewRecord { handlers, .. } => {
            for handler in handlers {
                match handler {
                    crate::ast::RecordHandler::On { bound, body, .. } => {
                        let mut scope = std::collections::BTreeSet::new();
                        if let Some(bound) = bound { scope.insert(bound.text.clone()); }
                        scopes.push(scope);
                        walk_block_assignments(file, body, live, scopes, errors);
                        scopes.pop();
                    }
                    crate::ast::RecordHandler::Every { body, .. } => {
                        walk_block_assignments(file, body, live, scopes, errors);
                    }
                }
            }
        }
        Item::Override { params, body, .. } => {
            if let Some(body) = body {
                scopes.push(params.iter().map(|p| p.text.clone()).collect());
                walk_block_assignments(file, body, live, scopes, errors);
                scopes.pop();
            }
        }
        Item::Const { .. } | Item::Var(_) | Item::Event { .. } | Item::Class { .. } => {}
    }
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

//! Quick fixes and source actions derived from the compiler's own `uw fix imports` suggestions.

use std::path::Path;

use serde_json::{Value, json};

/// The `uw fix imports` suggestion for the entry file: inserts every missing `import` line right
/// after the buffer's last import (at the top when it has none), matching `fix::add_to_main`'s
/// placement and the buffer's line ending. Offered only on the project's entry file.
pub(super) fn missing_import_action(
    folder: &Path,
    path: &Path,
    text: &str,
    uri: &str,
) -> Option<Value> {
    let entry = folder.join(uw_core::project::entry_file(folder));
    if !super::same_fs_path(path, &entry) {
        return None;
    }
    let lines = crate::fix::missing_imports(folder).ok()?;
    if lines.is_empty() {
        return None;
    }
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let line_count = text.split('\n').count();
    let after = text
        .split_inclusive('\n')
        .enumerate()
        .filter(|(_, line)| line.trim_start().starts_with("import "))
        .map(|(index, _)| index + 1)
        .last()
        .unwrap_or(0);
    let (line, character, new_text) = if after >= line_count {
        let last_line = line_count.saturating_sub(1);
        let last_text = text.split('\n').nth(last_line).unwrap_or("");
        let col = last_text.chars().count();
        (last_line, col, format!("{newline}{}", lines.join(newline)))
    } else {
        (
            after,
            0usize,
            lines
                .iter()
                .map(|line| format!("{line}{newline}"))
                .collect::<String>(),
        )
    };
    let edit = json!({
        "range": {
            "start": { "line": line, "character": character },
            "end": { "line": line, "character": character },
        },
        "newText": new_text,
    });
    let mut changes = serde_json::Map::new();
    changes.insert(uri.to_owned(), Value::Array(vec![edit]));
    Some(json!({
        "title": "Add missing imports (uw fix imports)",
        "kind": "source.fixAll",
        "edit": { "changes": Value::Object(changes) },
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_import_action_inserts_after_the_last_import_of_the_entry() {
        let dir = std::env::temp_dir().join(format!("uw_lsp_actions_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("features")).unwrap();
        let main_path = dir.join("main.uw");
        let text = "import a\nvar x = 0\n";
        std::fs::write(&main_path, text).unwrap();
        std::fs::write(dir.join("features").join("a.uw"), "var a = 0\n").unwrap();
        std::fs::write(dir.join("features").join("c.uw"), "var c = 0\n").unwrap();
        let folder = dir.clone();
        let uri = super::super::path_to_uri(&main_path);
        let action = missing_import_action(&folder, &main_path, text, &uri).expect("action");
        assert_eq!(action["kind"], "source.fixAll");
        let edit = &action["edit"]["changes"][uri.as_str()][0];
        assert_eq!(edit["range"]["start"], json!({"line":1,"character":0}));
        assert_eq!(edit["newText"], "import c\n");
        let applied = super::super::splice_range(text, &edit["range"], "import c\n");
        assert_eq!(applied, "import a\nimport c\nvar x = 0\n");
        // A non-entry file never gets the entry-file action.
        let feature = dir.join("features").join("a.uw");
        assert!(missing_import_action(&folder, &feature, "var a = 0\n", "file:///x").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

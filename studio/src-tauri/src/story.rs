//! Story Atelier (Hikaye Atolyesi) backend.
//!
//! Read model: a side-effect-free project index of story declarations
//! (`talk`/`reply`, `menu`, `extend`/`new menu...`, `override`, `on menu.*.enter`,
//! `new dialog`) plus Native dialog/menu metadata from the atlas.
//!
//! Write model: span-based source patches for one `.uw` file at a time.
//! Every write checks the caller's expected SHA-256, re-parses the candidate
//! with `uw_core::parse`, rotates a backup under
//! `.uw-studio/backups/hikaye/` (manifest, 20 per file) and replaces the target
//! atomically (temp file + sync + rename). Nothing outside the workspace root
//! and nothing in the kit folder or `records/` can be written.

use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use uw_core::ast::{Expr, Item, OptionPlace, Path as AstPath, Span};

/// Lowercase hex SHA-256 of `data` (self-contained; no dependency on the
/// test-only hash helper in `platform`).
fn story_sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut state: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[i * 4], chunk[i * 4 + 1], chunk[i * 4 + 2], chunk[i * 4 + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h) =
            (state[0], state[1], state[2], state[3], state[4], state[5], state[6], state[7]);
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = h.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            h = g; g = f; f = e; e = d.wrapping_add(t1);
            d = c; c = b; b = a; a = t1.wrapping_add(t2);
        }
        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
        state[4] = state[4].wrapping_add(e);
        state[5] = state[5].wrapping_add(f);
        state[6] = state[6].wrapping_add(g);
        state[7] = state[7].wrapping_add(h);
    }
    let mut out = String::with_capacity(64);
    for word in state {
        out.push_str(&format!("{word:08x}"));
    }
    out
}

const BACKUP_TOOL: &str = "hikaye";
const BACKUP_ROOT: &str = ".uw-studio/backups";
const MAX_BACKUPS_PER_FILE: usize = 20;

/// Initial dialog states from the kit (`Module_system 1.171/process_dialogs.py`,
/// `compile_sentence_tokens`); every other state is reached from these.
const INITIAL_DIALOG_STATES: &[&str] = &[
    "start",
    "party_encounter",
    "prisoner_liberated",
    "enemy_defeated",
    "party_relieved",
    "event_triggered",
    "close_window",
    "trade",
    "exchange_members",
    "trade_prisoners",
    "buy_mercenaries",
    "view_char",
    "training",
    "member_chat",
    "prisoner_chat",
];

const MNF_FLAGS: &[(u64, &str)] = &[
    (0x0000_0001, "mnf.join_battle"),
    (0x0000_0010, "mnf.auto_enter"),
    (0x0000_0100, "mnf.enable_hot_keys"),
    (0x0000_0200, "mnf.disable_all_keys"),
    (0x0000_1000, "mnf.scale_picture"),
];

// ---------------------------------------------------------------------------
// Small source helpers
// ---------------------------------------------------------------------------

fn raw<'a>(src: &'a str, span: Span) -> &'a str {
    src.get(span.start..span.end).unwrap_or("")
}

fn line_at(src: &str, offset: usize) -> usize {
    let end = offset.min(src.len());
    src.as_bytes()[..end].iter().filter(|&&b| b == b'\n').count() + 1
}

fn is_ident(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn skip_ws_and_comments(src: &str, mut i: usize) -> usize {
    let bytes = src.as_bytes();
    loop {
        while i < bytes.len() && (bytes[i] as char).is_whitespace() {
            i += 1;
        }
        if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'/' {
            i += 2;
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(bytes.len());
            continue;
        }
        break;
    }
    i
}

/// Byte index of the `}` matching the `{` at `open`.
fn brace_match(src: &str, open: usize) -> Option<usize> {
    let bytes = src.as_bytes();
    if bytes.get(open) != Some(&b'{') {
        return None;
    }
    let mut depth = 0usize;
    let mut i = open;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'"' {
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b'\\' {
                    i += 2;
                    continue;
                }
                if bytes[i] == b'"' {
                    break;
                }
                i += 1;
            }
            i += 1;
            continue;
        }
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            i += 2;
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i += 2;
            continue;
        }
        if b == b'{' {
            depth += 1;
        } else if b == b'}' {
            depth -= 1;
            if depth == 0 {
                return Some(i);
            }
        }
        i += 1;
    }
    None
}

/// First occurrence of `needle` outside strings and comments within `start..end`.
fn find_outside(src: &str, start: usize, end: usize, needle: u8) -> Option<usize> {
    let bytes = src.as_bytes();
    let mut i = start.min(bytes.len());
    let end = end.min(bytes.len());
    while i < end {
        let b = bytes[i];
        if b == b'"' {
            i += 1;
            while i < end {
                if bytes[i] == b'\\' {
                    i += 2;
                    continue;
                }
                if bytes[i] == b'"' {
                    break;
                }
                i += 1;
            }
            i += 1;
            continue;
        }
        if b == b'/' && i + 1 < end && bytes[i + 1] == b'/' {
            i += 2;
            while i < end && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if b == needle {
            return Some(i);
        }
        i += 1;
    }
    None
}

/// Full extent of a declaration whose AST span ends at the last statement or
/// expression (talk/menu option/override spans exclude the closing `}`).
fn decl_extent(src: &str, span: Span) -> (usize, usize) {
    let start = span.start.min(src.len());
    let end = span.end.min(src.len());
    let i = skip_ws_and_comments(src, end);
    let bytes = src.as_bytes();
    if i < bytes.len() && bytes[i] == b'{' {
        if let Some(close) = brace_match(src, i) {
            return (start, close + 1);
        }
    } else if i < bytes.len() && bytes[i] == b'}' {
        return (start, i + 1);
    }
    (start, end)
}

fn block_inner(src: &str, start: usize, end: usize) -> Option<String> {
    let open = find_outside(src, start, end, b'{')?;
    let close = brace_match(src, open)?;
    if close > end {
        return None;
    }
    Some(src[open + 1..close].trim().to_string())
}

fn unescape_quoted(raw_text: &str) -> String {
    let t = raw_text.trim();
    if t.len() < 2 || !t.starts_with('"') || !t.ends_with('"') {
        return t.to_string();
    }
    let inner = &t[1..t.len() - 1];
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some(other) => out.push(other),
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn expr_display(src: &str, expr: &Expr) -> String {
    unescape_quoted(raw(src, expr.span()))
}

fn expr_when(src: &str, when: &Option<Expr>) -> Option<String> {
    when.as_ref().map(|e| raw(src, e.span()).trim().to_string())
}

fn quote(text: &str) -> String {
    crate::commands::escape_uw_string_literal(text)
}

/// Strip common indentation and re-indent body lines under `base`.
fn reindent(body: &str, base: &str) -> String {
    let normalized = body.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = normalized.trim_matches('\n').lines().collect();
    let min_indent = lines
        .iter()
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.len() - l.trim_start().len())
        .min()
        .unwrap_or(0);
    let mut out = String::new();
    for line in lines {
        if line.trim().is_empty() {
            out.push('\n');
            continue;
        }
        out.push_str(base);
        out.push_str(&line[min_indent.min(line.len())..].trim_end());
        out.push('\n');
    }
    out
}

fn parser_stem(rel: &str) -> String {
    Path::new(rel)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("file")
        .to_string()
}

fn parse_file(rel: &str, content: &str) -> Result<uw_core::ast::File, String> {
    uw_core::parse(&parser_stem(rel), rel, content).map_err(|errs| {
        let first = errs
            .first()
            .map(|e| format!("satir {}: {}", e.line, e.message))
            .unwrap_or_else(|| "bilinmeyen ayristirma hatasi".to_string());
        format!("Aday metin ayristirilamadi, yazma iptal: {first}")
    })
}

fn apply_splice(src: &str, start: usize, end: usize, replacement: &str) -> String {
    let start = start.min(src.len());
    let end = end.min(src.len()).max(start);
    let mut out = String::with_capacity(src.len() + replacement.len());
    out.push_str(&src[..start]);
    out.push_str(replacement);
    out.push_str(&src[end..]);
    out
}

/// Removes a whole declaration including its own line when it stands alone.
fn remove_decl(src: &str, start: usize, end: usize) -> String {
    let bytes = src.as_bytes();
    let mut s = start;
    while s > 0 && (bytes[s - 1] == b' ' || bytes[s - 1] == b'\t') {
        s -= 1;
    }
    let line_start = match src[..s].rfind('\n') {
        Some(p) => p + 1,
        None => 0,
    };
    if src[line_start..s].trim().is_empty() {
        s = line_start;
    }
    let mut e = end;
    let mut probe = e;
    while probe < bytes.len() && (bytes[probe] == b' ' || bytes[probe] == b'\t' || bytes[probe] == b'\r') {
        probe += 1;
    }
    if probe < bytes.len() && bytes[probe] == b'\n' {
        e = probe + 1;
    } else if probe >= bytes.len() {
        e = probe;
    }
    let mut out = apply_splice(src, s, e, "");
    // Collapse a doubled blank line left where the declaration stood.
    let b = out.as_bytes();
    let cut = s.min(b.len());
    if cut > 0 && cut < b.len() && b[cut - 1] == b'\n' && b[cut] == b'\n' {
        out.remove(cut);
    }
    out
}

fn append_decl(src: &str, decl: &str) -> String {
    let trimmed = src.trim_end();
    if trimmed.is_empty() {
        format!("{}\n", decl.trim_end())
    } else {
        format!("{}\n\n{}\n", trimmed, decl.trim_end())
    }
}

fn insert_after_offset(src: &str, offset: usize, decl: &str) -> String {
    let mut at = offset.min(src.len());
    let bytes = src.as_bytes();
    while at < bytes.len() && bytes[at] != b'\n' {
        at += 1;
    }
    let tail = &src[at..];
    let prefix = &src[..at];
    if tail.starts_with("\r\n") {
        format!("{prefix}\r\n\r\n{}\r\n{}", decl.trim_end(), &tail[2..])
    } else {
        format!("{prefix}\n\n{}\n{}", decl.trim_end(), tail.strip_prefix('\n').unwrap_or(tail))
    }
}

// ---------------------------------------------------------------------------
// Canonical declaration writers
// ---------------------------------------------------------------------------

fn gen_talk_expr(player: bool, from: &str, to: &str, text_expr: &str, when: Option<&str>, body: &str) -> String {
    let mut out = format!(
        "{} {} -> {} {}",
        if player { "reply" } else { "talk" },
        from,
        to,
        text_expr
    );
    if let Some(w) = when.map(str::trim).filter(|w| !w.is_empty()) {
        out.push_str(" when ");
        out.push_str(w);
    }
    if !body.trim().is_empty() {
        out.push_str(" {\n");
        out.push_str(&reindent(body, "  "));
        out.push('}');
    }
    out
}

fn gen_menu_option(keyword: &str, id: &str, text: &str, when: Option<&str>, body: &str) -> String {
    let mut out = format!("{} {} {}", keyword, id, quote(text));
    if let Some(w) = when.map(str::trim).filter(|w| !w.is_empty()) {
        out.push_str(" when ");
        out.push_str(w);
    }
    if body.trim().is_empty() {
        out.push_str(" {\n}");
    } else {
        out.push_str(" {\n");
        out.push_str(&reindent(body, "  "));
        out.push('}');
    }
    out
}

fn gen_override(
    target: &str,
    text: Option<&str>,
    when: Option<&str>,
    disable: bool,
    body: Option<&str>,
) -> String {
    if disable {
        return format!("override {} when false", target);
    }
    let mut out = format!("override {}", target);
    if let Some(t) = text {
        out.push(' ');
        out.push_str(&quote(t));
    }
    if let Some(w) = when.map(str::trim).filter(|w| !w.is_empty()) {
        out.push_str(" when ");
        out.push_str(w);
    }
    if let Some(b) = body.map(str::trim).filter(|b| !b.is_empty()) {
        out.push_str(" {\n");
        out.push_str(&reindent(b, "  "));
        out.push('}');
    }
    out
}

fn normalize_flags(flags: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for f in flags {
        let t = f.trim();
        if t.is_empty() {
            continue;
        }
        let full = if t.starts_with("mnf.") {
            t.to_string()
        } else {
            format!("mnf.{t}")
        };
        if !out.contains(&full) {
            out.push(full);
        }
    }
    out
}

fn normalize_color(color: &str) -> Result<Option<String>, String> {
    let t = color.trim();
    if t.is_empty() {
        return Ok(None);
    }
    let hex = t.strip_prefix('#').unwrap_or(t);
    if hex.len() != 6 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(format!("Gecersiz renk '{}': #RRGGBB beklenir", color));
    }
    Ok(Some(format!("#{}", hex.to_ascii_uppercase())))
}

fn gen_flags_expr(flags: &[String], color: Option<&str>) -> Option<String> {
    let mut parts = normalize_flags(flags);
    if let Some(c) = color {
        parts.push(format!("text_color({c})"));
    }
    if parts.is_empty() {
        None
    } else {
        Some(format!("({})", parts.join(", ")))
    }
}

fn gen_menu(
    name: &str,
    text: &str,
    flags: &[String],
    color: Option<&str>,
    mesh_name: Option<&str>,
    background_mesh: Option<&str>,
    options: &[Value],
) -> Result<String, String> {
    if !is_ident(name) {
        return Err(format!("Gecersiz menu adi '{}': ASCII harf/rakam/_ olmali", name));
    }
    let mut out = format!("menu {} {{\n    text = {}\n", name, quote(text));
    if let Some(expr) = gen_flags_expr(flags, color) {
        out.push_str(&format!("    flags = {}\n", expr));
    }
    if let Some(mn) = mesh_name.filter(|s| !s.trim().is_empty()) {
        if !is_ident(mn.trim()) {
            return Err(format!("Gecersiz mesh_name '{}'", mn));
        }
        out.push_str(&format!("    mesh_name = {}\n", mn.trim()));
    }
    if let Some(mesh) = background_mesh.filter(|s| !s.trim().is_empty()) {
        let m = mesh.trim().strip_prefix("mesh.").unwrap_or(mesh.trim());
        if !is_ident(m) {
            return Err(format!("Gecersiz arka plan mesh adi '{}'", mesh));
        }
        out.push_str(&format!(
            "\n    on enter {{\n        game.background_mesh = mesh.{}\n    }}\n",
            m
        ));
    }
    for opt in options {
        let id = opt.get("id").and_then(Value::as_str).unwrap_or("").trim();
        if !is_ident(id) {
            return Err(format!("Gecersiz secenek kimligi '{}'", id));
        }
        let text = opt.get("text").and_then(Value::as_str).unwrap_or("");
        let when = opt.get("when").and_then(Value::as_str);
        let body = opt.get("body").and_then(Value::as_str).unwrap_or("");
        out.push('\n');
        out.push_str(&reindent(&gen_menu_option("option", id, text, when, body), "    "));
        out.push('\n');
    }
    out.push_str("}\n");
    Ok(out)
}

// ---------------------------------------------------------------------------
// Project index (read model)
// ---------------------------------------------------------------------------

fn read_text_capped(path: &Path, cap: usize) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    if meta.len() as usize > cap {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    String::from_utf8(bytes).ok()
}

fn collect_uw_files(root: &Path) -> Vec<(String, PathBuf)> {
    fn walk(root: &Path, dir: &Path, depth: usize, out: &mut Vec<(String, PathBuf)>) {
        if depth > 10 || out.len() >= 600 {
            return;
        }
        let Ok(rd) = std::fs::read_dir(dir) else {
            return;
        };
        let mut entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
        entries.sort();
        for path in entries {
            let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            if path.is_dir() {
                if name.starts_with('.')
                    || name.eq_ignore_ascii_case("target")
                    || name.eq_ignore_ascii_case("node_modules")
                    || name.to_ascii_lowercase().starts_with("module_system")
                    || name.eq_ignore_ascii_case("records")
                {
                    continue;
                }
                if path != root && path.join("main.uw").is_file() {
                    continue;
                }
                walk(root, &path, depth + 1, out);
            } else if path.extension().and_then(|s| s.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("uw")) {
                let rel = path
                    .strip_prefix(root)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .replace('\\', "/");
                out.push((rel, path));
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, 0, &mut out);
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

fn place_json(place: &OptionPlace) -> Value {
    match place {
        OptionPlace::End => Value::Null,
        OptionPlace::After(path) => json!({
            "kind": "after",
            "anchor": path.parts.last().map(|p| p.text.clone()).unwrap_or_default(),
        }),
        OptionPlace::Before(path) => json!({
            "kind": "before",
            "anchor": path.parts.last().map(|p| p.text.clone()).unwrap_or_default(),
        }),
    }
}

fn path_text(path: &AstPath) -> String {
    path.parts.iter().map(|p| p.text.as_str()).collect::<Vec<_>>().join(".")
}

fn parse_flag_info(flags_raw: &str) -> (Vec<String>, Option<String>) {
    let mut flags = Vec::new();
    let bytes = flags_raw.as_bytes();
    let needle = b"mnf.";
    let mut i = 0;
    while i + needle.len() <= bytes.len() {
        if &bytes[i..i + needle.len()] == needle {
            let start = i;
            let mut j = i + needle.len();
            while j < bytes.len() && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_') {
                j += 1;
            }
            if j > i + needle.len() {
                flags.push(flags_raw[start..j].to_string());
            }
            i = j;
        } else {
            i += 1;
        }
    }
    let lower = flags_raw.to_ascii_lowercase();
    let color = lower.find("text_color(").and_then(|p| {
        let rest = &flags_raw[p + "text_color(".len()..];
        let close = rest.find(')')?;
        let val = rest[..close].trim();
        if val.starts_with('#') {
            Some(val.to_ascii_uppercase())
        } else {
            None
        }
    });
    (flags, color)
}

fn mesh_from_body(body: &str) -> Option<String> {
    let mut found = None;
    for line in body.lines() {
        let t = line.trim();
        if let Some(pos) = t.find("game.background_mesh") {
            let rest = &t[pos + "game.background_mesh".len()..];
            if let Some(eq) = rest.find('=') {
                let value = rest[eq + 1..].trim().trim_end_matches(';').trim();
                let name = value.strip_prefix("mesh.").unwrap_or(value);
                let name: String = name
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                    .collect();
                if !name.is_empty() {
                    found = Some(name);
                }
            }
        }
    }
    found
}

fn menu_option_json(src: &str, opt: &uw_core::ast::MenuOption) -> Value {
    let (start, end) = decl_extent(src, opt.span);
    let body = block_inner(src, start, end).unwrap_or_default();
    let line = line_at(src, opt.span.start);
    json!({
        "id": opt.id.text,
        "text": expr_display(src, &opt.text),
        "when": expr_when(src, &opt.when),
        "body": body,
        "place": place_json(&opt.place),
        "line": line,
        "end_line": line_at(src, end),
    })
}

fn resolve_root(root: &str) -> Result<PathBuf, String> {
    let p = Path::new(root);
    if !p.is_dir() {
        return Err(format!("Proje klasoru bulunamadi: {root}"));
    }
    p.canonicalize().map_err(|e| format!("{root}: {e}"))
}

pub(crate) fn build_project_index(root: &Path) -> Result<Value, String> {
    let canon = root.canonicalize().map_err(|e| format!("{}: {e}", root.display()))?;
    let mut files = serde_json::Map::new();
    let mut dialogs = Vec::new();
    let mut menus = Vec::new();
    let mut extends = Vec::new();
    let mut override_dialogs = Vec::new();
    let mut override_menus = Vec::new();
    let mut override_menu_options = Vec::new();
    let mut new_dialogs = Vec::new();
    let mut menu_enter_hooks = Vec::new();
    let mut parse_errors = Vec::new();

    for (rel, abs) in collect_uw_files(&canon) {
        let Some(content) = read_text_capped(&abs, 4 * 1024 * 1024) else {
            continue;
        };
        let sha = story_sha256_hex(content.as_bytes());
        files.insert(
            rel.clone(),
            json!({
                "sha256": sha,
                "bytes": content.len(),
                "lines": content.lines().count(),
            }),
        );
        let parsed = match parse_file(&rel, &content) {
            Ok(f) => f,
            Err(e) => {
                parse_errors.push(json!({ "file": rel, "message": e }));
                continue;
            }
        };
        for item in &parsed.items {
            match item {
                Item::Talk {
                    player,
                    from,
                    to,
                    text,
                    when,
                    span,
                    ..
                } => {
                    let (start, end) = decl_extent(&content, *span);
                    let body = block_inner(&content, start, end).unwrap_or_default();
                    let line = line_at(&content, span.start);
                    dialogs.push(json!({
                        "state": from.text,
                        "to": to.text,
                        "player": *player,
                        "text": expr_display(&content, text),
                        "when": expr_when(&content, when),
                        "body": body,
                        "has_body": content[start..end].contains('{'),
                        "file": rel,
                        "line": line,
                        "end_line": line_at(&content, end),
                    }));
                }
                Item::Menu {
                    name,
                    fields,
                    handlers,
                    options,
                    span,
                } => {
                    let mut text_value = String::new();
                    let mut flags_raw: Option<String> = None;
                    let mut flags = Vec::new();
                    let mut text_color: Option<String> = None;
                    let mut mesh_name: Option<String> = None;
                    let mut extra_fields = Vec::new();
                    for (fname, fexpr) in fields {
                        match fname.text.as_str() {
                            "text" => text_value = expr_display(&content, fexpr),
                            "flags" => {
                                let r = raw(&content, fexpr.span()).trim().to_string();
                                let (fl, col) = parse_flag_info(&r);
                                flags = fl;
                                text_color = col;
                                flags_raw = Some(r);
                            }
                            "mesh_name" => {
                                mesh_name = Some(raw(&content, fexpr.span()).trim().to_string());
                            }
                            other => extra_fields.push(json!({
                                "name": other,
                                "raw": raw(&content, fexpr.span()).trim(),
                            })),
                        }
                    }
                    let mut enter_body: Option<String> = None;
                    for h in handlers {
                        let ev: Vec<&str> = h.event.parts.iter().map(|p| p.text.as_str()).collect();
                        if ev.as_slice() == ["enter"] {
                            let (hs, he) = decl_extent(&content, h.span);
                            enter_body = Some(block_inner(&content, hs, he).unwrap_or_default());
                        }
                    }
                    let opts: Vec<Value> = options.iter().map(|o| menu_option_json(&content, o)).collect();
                    let line = line_at(&content, span.start);
                    menus.push(json!({
                        "name": name.text,
                        "text": text_value,
                        "flags": flags,
                        "flags_raw": flags_raw,
                        "text_color": text_color,
                        "mesh_name": mesh_name,
                        "extra_fields": extra_fields,
                        "enter_body": enter_body,
                        "background_mesh": enter_body.as_deref().and_then(mesh_from_body),
                        "options": opts,
                        "file": rel,
                        "line": line,
                        "end_line": line_at(&content, span.end),
                    }));
                }
                Item::Extend { target, options, span } => {
                    let parts: Vec<&str> = target.parts.iter().map(|p| p.text.as_str()).collect();
                    if parts.first() == Some(&"menu") && parts.len() >= 2 {
                        let menu = parts[1].to_string();
                        let raw_start = &content[span.start.min(content.len())..];
                        let syntax = if raw_start.trim_start().starts_with("new ") { "new" } else { "extend" };
                        for opt in options {
                            let (os, oe) = decl_extent(&content, opt.span);
                            let body = block_inner(&content, os, oe).unwrap_or_default();
                            let line = line_at(&content, opt.span.start);
                            extends.push(json!({
                                "menu": menu,
                                "syntax": syntax,
                                "id": opt.id.text,
                                "text": expr_display(&content, &opt.text),
                                "when": expr_when(&content, &opt.when),
                                "body": body,
                                "place": place_json(&opt.place),
                                "file": rel,
                                "line": line,
                                "end_line": line_at(&content, oe),
                                "item_line": line_at(&content, span.start),
                                "item_end_line": line_at(&content, span.end),
                            }));
                        }
                    }
                }
                Item::Override {
                    target,
                    index,
                    text,
                    when,
                    disable,
                    body,
                    span,
                    ..
                } => {
                    let parts: Vec<&str> = target.parts.iter().map(|p| p.text.as_str()).collect();
                    let (start, end) = decl_extent(&content, *span);
                    let body_raw = if body.is_some() {
                        block_inner(&content, start, end)
                    } else {
                        None
                    };
                    let line = line_at(&content, span.start);
                    let base = json!({
                        "text": text.as_ref().map(|e| expr_display(&content, e)),
                        "when": expr_when(&content, when),
                        "disable": *disable,
                        "body": body_raw,
                        "has_body": body.is_some(),
                        "file": rel,
                        "line": line,
                        "end_line": line_at(&content, end),
                    });
                    if parts.first() == Some(&"dialog") && parts.len() == 2 {
                        if let Some((n, _)) = index {
                            let mut v = base.clone();
                            v["state"] = json!(parts[1]);
                            v["index"] = json!(*n);
                            v["target"] = json!(format!("dialog.{}[{}]", parts[1], n));
                            override_dialogs.push(v);
                        }
                    } else if parts.first() == Some(&"menu") && parts.len() == 2 {
                        let mut v = base.clone();
                        v["menu"] = json!(parts[1]);
                        override_menus.push(v);
                    } else if parts.first() == Some(&"menu") && parts.len() >= 3 {
                        let opt_idx = if parts.get(2) == Some(&"option") && parts.len() >= 4 { 3 } else { 2 };
                        let mut v = base.clone();
                        v["menu"] = json!(parts[1]);
                        v["optionId"] = json!(parts[opt_idx]);
                        v["target"] = json!(format!("menu.{}.{}", parts[1], parts[opt_idx]));
                        override_menu_options.push(v);
                    }
                }
                Item::NewRecord { kind, id, span, .. } => {
                    if kind.text == "dialog" {
                        let (start, end) = decl_extent(&content, *span);
                        new_dialogs.push(json!({
                            "id": id.text,
                            "file": rel,
                            "line": line_at(&content, span.start),
                            "end_line": line_at(&content, end),
                            "raw": content.get(start..end).unwrap_or("").to_string(),
                        }));
                    }
                }
                Item::On { event, body, span, .. } => {
                    let parts: Vec<&str> = event.parts.iter().map(|p| p.text.as_str()).collect();
                    if parts.len() == 3 && parts[0] == "menu" && parts[2] == "enter" {
                        let (start, end) = decl_extent(&content, *span);
                        let body_raw = block_inner(&content, start, end).unwrap_or_default();
                        menu_enter_hooks.push(json!({
                            "menu": parts[1],
                            "body": body_raw,
                            "file": rel,
                            "line": line_at(&content, span.start),
                            "end_line": line_at(&content, end),
                        }));
                    }
                    let _ = body;
                }
                _ => {}
            }
        }
    }

    Ok(json!({
        "format": "uw-story-index/1",
        "files": files,
        "dialogs": dialogs,
        "menus": menus,
        "extends": extends,
        "overrideDialogs": override_dialogs,
        "overrideMenus": override_menus,
        "overrideMenuOptions": override_menu_options,
        "newDialogs": new_dialogs,
        "menuEnterHooks": menu_enter_hooks,
        "parseErrors": parse_errors,
    }))
}

pub(crate) fn story_project_index_inner(root: &str) -> Result<Value, String> {
    let canon = resolve_root(root)?;
    build_project_index(&canon)
}

// ---------------------------------------------------------------------------
// Native atlas catalogs (dialogs, menus, meshes)
// ---------------------------------------------------------------------------

fn studio_value_list(value: &Value) -> Option<&Vec<Value>> {
    value
        .get("list")
        .and_then(Value::as_array)
        .or_else(|| value.as_array())
}

fn raw_ops_json(atlas: &uw_atlas::Atlas, raw_block: &Value) -> Value {
    let flag = |name: &str| atlas.op(name).map(|op| op.code).unwrap_or(0);
    let (neg, or_next) = (flag("neg"), flag("this_or_next"));
    let Some(ops) = uw_decomp::parse_ops(raw_block) else {
        return Value::Array(Vec::new());
    };
    let mut out = Vec::new();
    for raw_op in ops {
        let Some(op) = atlas.op_for_code(raw_op.code) else {
            continue;
        };
        let args: Vec<Value> = raw_op
            .args
            .iter()
            .map(|a| {
                Value::String(match a {
                    uw_decomp::RawArg::Int(n) => {
                        if (72057594037927936..72057594037927936 + 64).contains(n) {
                            format!("reg{}", n - 72057594037927936)
                        } else {
                            n.to_string()
                        }
                    }
                    uw_decomp::RawArg::Str(s) => s.clone(),
                })
            })
            .collect();
        out.push(json!({
            "op": op.name,
            "args": args,
            "not": neg != 0 && raw_op.code & neg != 0,
            "or_next": or_next != 0 && raw_op.code & or_next != 0,
        }));
    }
    Value::Array(out)
}

fn decode_speaker(value: Option<&Value>) -> Value {
    let raw = match value {
        Some(Value::Number(n)) => n.as_u64().or_else(|| n.as_i64().map(|v| v as u64)),
        Some(Value::String(s)) => s.trim().parse::<u64>().ok(),
        _ => None,
    };
    let Some(v) = raw else {
        return json!({ "flags": [], "troop": null });
    };
    let mut flags = Vec::new();
    let low = v & 0xfff;
    if v & 0x0001_0000 != 0 {
        flags.push("plyr");
    }
    if v & 0x0002_0000 != 0 {
        flags.push("party_tpl");
    }
    if v & 0x0004_0000 != 0 {
        flags.push("auto_proceed");
    }
    if v & 0x0008_0000 != 0 {
        flags.push("multi_line");
    }
    match v & 0xf000 {
        0x1000 => flags.push("repeat_for_factions"),
        0x2000 => flags.push("repeat_for_parties"),
        0x3000 => flags.push("repeat_for_troops"),
        0x4000 => flags.push("repeat_for_100"),
        0x5000 => flags.push("repeat_for_1000"),
        _ => {}
    }
    let troop = if low == 0xfff {
        flags.push("anyone");
        None
    } else {
        Some(low)
    };
    json!({ "flags": flags, "troop": troop })
}

pub(crate) fn story_native_dialogs_inner(
    root: Option<&Path>,
    state: Option<&str>,
) -> Result<Value, String> {
    let base = root
        .map(Path::to_path_buf)
        .unwrap_or_else(|| crate::workspace_tools::staging_atlas_cwd());
    let (atlas, _viewer) = crate::workspace_tools::cached_atlas_and_viewer(&base)?;
    let table = atlas
        .tables
        .get("dialogs")
        .ok_or_else(|| "Atlasta `dialogs` tablosu yok".to_string())?;
    let module = format!("{}.py", table.module.trim_end_matches(".py"));
    let initial: BTreeSet<&str> = INITIAL_DIALOG_STATES.iter().copied().collect();

    if let Some(state) = state.map(str::trim).filter(|s| !s.is_empty()) {
        let matching: Vec<&uw_atlas::Entry> = table
            .entries
            .iter()
            .filter(|e| {
                studio_value_list(&e.value)
                    .and_then(|f| f.get(1))
                    .and_then(Value::as_str)
                    == Some(state)
            })
            .collect();
        if matching.is_empty() {
            return Err(format!("Kitte '{state}' diyalog durumu yok (durum listesine bakin)"));
        }
        let mut lines = Vec::new();
        for (n, entry) in matching.iter().enumerate() {
            let Some(fields) = studio_value_list(&entry.value) else {
                continue;
            };
            let text = fields.get(3).and_then(Value::as_str).unwrap_or("");
            let to = fields.get(4).and_then(Value::as_str).unwrap_or("");
            let condition = fields
                .get(2)
                .map(|r| raw_ops_json(atlas, r))
                .unwrap_or_else(|| Value::Array(Vec::new()));
            let does = fields
                .get(5)
                .map(|r| raw_ops_json(atlas, r))
                .unwrap_or_else(|| Value::Array(Vec::new()));
            let source = entry
                .line
                .map(|l| format!("{module}:{l}"))
                .unwrap_or_else(|| entry.id.clone().unwrap_or_default());
            lines.push(json!({
                "native_index": n,
                "key": format!("dialog.{state}[{n}]"),
                "speaker": decode_speaker(fields.first()),
                "text": text,
                "to": to,
                "conditional": !condition.as_array().map(|a| a.is_empty()).unwrap_or(true),
                "condition": condition,
                "does": does,
                "source": source,
            }));
        }
        return Ok(json!({
            "state": state,
            "line_count": lines.len(),
            "is_initial": initial.contains(state),
            "lines": lines,
        }));
    }

    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for entry in &table.entries {
        if let Some(state) = studio_value_list(&entry.value)
            .and_then(|f| f.get(1))
            .and_then(Value::as_str)
        {
            *counts.entry(state.to_string()).or_default() += 1;
        }
    }
    let states: Vec<Value> = counts
        .iter()
        .map(|(state, count)| {
            json!({
                "state": state,
                "line_count": count,
                "is_initial": initial.contains(state.as_str()),
            })
        })
        .collect();
    Ok(json!({
        "state_count": states.len(),
        "line_count": table.entries.len(),
        "states": states,
    }))
}

pub(crate) fn story_native_menus_inner(root: Option<&Path>) -> Result<Value, String> {
    let base = root
        .map(Path::to_path_buf)
        .unwrap_or_else(|| crate::workspace_tools::staging_atlas_cwd());
    let (atlas, _viewer) = crate::workspace_tools::cached_atlas_and_viewer(&base)?;
    let table = atlas
        .tables
        .get("menus")
        .ok_or_else(|| "Atlasta `menus` tablosu yok".to_string())?;
    let module = format!("{}.py", table.module.trim_end_matches(".py"));
    let mut menus = serde_json::Map::new();
    for entry in &table.entries {
        let Some(name) = entry.name.as_deref() else {
            continue;
        };
        if name.is_empty() || menus.contains_key(name) {
            continue;
        }
        let Some(fields) = studio_value_list(&entry.value) else {
            continue;
        };
        let packed = match fields.get(1) {
            Some(Value::Number(n)) => n.as_u64().unwrap_or(0),
            Some(Value::String(s)) => s.trim().parse::<u64>().unwrap_or(0),
            _ => 0,
        };
        let flags: Vec<&str> = MNF_FLAGS
            .iter()
            .filter(|(bit, _)| packed & *bit != 0)
            .map(|(_, name)| *name)
            .collect();
        let color_bits = (packed >> 32) & 0xff_ffff;
        let text_color = if color_bits != 0 {
            Some(format!("#{:06X}", color_bits))
        } else {
            None
        };
        let mesh_name = fields.get(3).and_then(Value::as_str).unwrap_or("none");
        let source = entry
            .line
            .map(|l| format!("{module}:{l}"))
            .unwrap_or_else(|| entry.id.clone().unwrap_or_default());
        menus.insert(
            name.to_string(),
            json!({
                "flags": flags,
                "text_color": text_color,
                "mesh_name": mesh_name,
                "source": source,
            }),
        );
    }
    Ok(json!({ "menus": menus }))
}

// ---------------------------------------------------------------------------
// Safe write + backups
// ---------------------------------------------------------------------------

fn normalize_rel(rel: &str) -> Result<String, String> {
    let norm = rel.replace('\\', "/");
    let norm = norm.trim_start_matches("./").to_string();
    if norm.trim().is_empty() || norm.starts_with('/') || norm.contains(':') {
        return Err(format!("Gecersiz dosya yolu: {rel}"));
    }
    let parts: Vec<&str> = norm.split('/').collect();
    for part in &parts {
        if part.is_empty() || *part == "." || *part == ".." {
            return Err(format!("Gecersiz dosya yolu: {rel}"));
        }
        if part.starts_with('.') {
            return Err(format!("Gizli klasor/dosyaya yazilmaz: {rel}"));
        }
    }
    if parts.first() == Some(&"records") {
        return Err(format!("`records/` klasorune yazilmaz: {rel}"));
    }
    if !norm.to_ascii_lowercase().ends_with(".uw") {
        return Err(format!("Yalniz .uw dosyasina yazilir: {rel}"));
    }
    Ok(parts.join("/"))
}

fn resolve_uw_path(root: &Path, rel: &str) -> Result<(PathBuf, String, PathBuf), String> {
    let canon = root.canonicalize().map_err(|e| format!("{}: {e}", root.display()))?;
    let norm = normalize_rel(rel)?;
    let path = canon.join(norm.replace('/', std::path::MAIN_SEPARATOR_STR));
    let path_str = path.to_string_lossy().into_owned();
    crate::platform::ensure_write_allowed(&path_str)?;
    // Symlink/junction escape guard: canonicalize the nearest existing ancestor.
    let mut probe = path.clone();
    loop {
        if probe.exists() {
            let cp = probe.canonicalize().map_err(|e| format!("{}: {e}", probe.display()))?;
            if !cp.starts_with(&canon) {
                return Err(format!("Dosya proje klasorunun disinda: {rel}"));
            }
            break;
        }
        match probe.parent() {
            Some(p) if p != probe => probe = p.to_path_buf(),
            _ => return Err(format!("Dosya yolu cozulemedi: {rel}")),
        }
    }
    Ok((canon, norm, path))
}

fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;
    use std::sync::atomic::{AtomicUsize, Ordering};
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let parent = path
        .parent()
        .ok_or_else(|| format!("Hedef klasor yok: {}", path.display()))?;
    std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    let fname = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("story.uw");
    let tmp = parent.join(format!(
        ".{fname}.{}.{}.tmp",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    let result = (|| -> Result<(), String> {
        let mut f = std::fs::File::create(&tmp).map_err(|e| format!("{}: {e}", tmp.display()))?;
        f.write_all(bytes).map_err(|e| format!("{}: {e}", tmp.display()))?;
        f.sync_all().map_err(|e| format!("{}: {e}", tmp.display()))?;
        drop(f);
        std::fs::rename(&tmp, path).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

fn now_millis() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

fn backup_dir(root: &Path) -> PathBuf {
    root.join(BACKUP_ROOT).join(BACKUP_TOOL)
}

fn backup_manifest(root: &Path) -> Value {
    let path = backup_dir(root).join("manifest.json");
    std::fs::read_to_string(&path)
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .filter(|v| v.get("entries").is_some_and(Value::is_array))
        .unwrap_or_else(|| json!({ "version": 1, "tool": BACKUP_TOOL, "entries": [] }))
}

fn write_backup(root: &Path, rel: &str, old: &[u8], edit_kind: &str) -> Result<Value, String> {
    let dir = backup_dir(root);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let stamp = now_millis();
    let safe: String = rel
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-' { c } else { '_' })
        .collect();
    let mut name = format!("{safe}.{stamp}.bak");
    let mut n = 1u32;
    while dir.join(&name).exists() {
        name = format!("{safe}.{stamp}-{n}.bak");
        n += 1;
    }
    atomic_write(&dir.join(&name), old)?;
    let sha = story_sha256_hex(old);
    let entry = json!({
        "file": rel,
        "backup": name,
        "sha256": sha,
        "timestamp": stamp,
        "bytes": old.len(),
        "editKind": edit_kind,
    });
    let mut manifest = backup_manifest(root);
    let entries = manifest
        .get_mut("entries")
        .and_then(Value::as_array_mut)
        .ok_or_else(|| "Yedek manifest bozuk".to_string())?;
    entries.push(entry.clone());
    // Rotate: keep only the newest 20 backups per file.
    let mut files_order: Vec<String> = entries
        .iter()
        .filter_map(|e| e.get("file").and_then(Value::as_str).map(str::to_string))
        .collect();
    files_order.sort();
    files_order.dedup();
    let mut removed_files = Vec::new();
    for file in files_order {
        let indexes: Vec<usize> = entries
            .iter()
            .enumerate()
            .filter(|(_, e)| e.get("file").and_then(Value::as_str) == Some(file.as_str()))
            .map(|(i, _)| i)
            .collect();
        if indexes.len() > MAX_BACKUPS_PER_FILE {
            let drop_count = indexes.len() - MAX_BACKUPS_PER_FILE;
            for idx in indexes.into_iter().take(drop_count) {
                if let Some(b) = entries[idx].get("backup").and_then(Value::as_str) {
                    removed_files.push(b.to_string());
                }
            }
            let drop_set: BTreeSet<usize> = entries
                .iter()
                .enumerate()
                .filter(|(_, e)| e.get("file").and_then(Value::as_str) == Some(file.as_str()))
                .map(|(i, _)| i)
                .take(drop_count)
                .collect();
            let mut kept = Vec::with_capacity(entries.len());
            for (i, e) in entries.iter().enumerate() {
                if !drop_set.contains(&i) {
                    kept.push(e.clone());
                }
            }
            *entries = kept;
        }
    }
    for rem in removed_files {
        let _ = std::fs::remove_file(dir.join(rem));
    }
    let text = serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?;
    atomic_write(&dir.join("manifest.json"), text.as_bytes())?;
    Ok(entry)
}

fn expected_hash(value: &Value, file: &str) -> Option<String> {
    value
        .as_array()
        .and_then(|arr| {
            arr.iter().find(|e| {
                e.get("file").and_then(Value::as_str).map(|f| f.replace('\\', "/"))
                    == Some(file.to_string())
            })
        })
        .and_then(|e| e.get("sha256").and_then(Value::as_str).map(str::to_string))
}

// ---------------------------------------------------------------------------
// Edit patches
// ---------------------------------------------------------------------------

fn str_field(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(Value::as_str).map(str::to_string)
}

enum Patch {
    Keep,
    Clear,
    Set(String),
}

fn patch_field(v: &Value, key: &str) -> Patch {
    match v.get(key) {
        None => Patch::Keep,
        Some(Value::Null) => Patch::Clear,
        Some(Value::String(s)) => {
            if s.trim().is_empty() {
                Patch::Clear
            } else {
                Patch::Set(s.trim().to_string())
            }
        }
        _ => Patch::Keep,
    }
}

fn origin_of(edit: &Value) -> Result<(String, usize), String> {
    let origin = edit.get("origin").ok_or_else(|| "origin eksik".to_string())?;
    let file = origin
        .get("file")
        .and_then(Value::as_str)
        .ok_or_else(|| "origin.file eksik".to_string())?;
    let line = origin
        .get("line")
        .and_then(Value::as_u64)
        .ok_or_else(|| "origin.line eksik".to_string())? as usize;
    Ok((file.to_string(), line))
}

struct TalkExtract {
    player: bool,
    from: String,
    to: String,
    text_expr: String,
    when: Option<String>,
    body: String,
    span: Span,
    extent_end: usize,
}

fn extract_talk(src: &str, item: &Item) -> Option<TalkExtract> {
    let Item::Talk {
        player,
        from,
        to,
        text,
        when,
        span,
        ..
    } = item
    else {
        return None;
    };
    let (start, end) = decl_extent(src, *span);
    let body = block_inner(src, start, end).unwrap_or_default();
    Some(TalkExtract {
        player: *player,
        from: from.text.clone(),
        to: to.text.clone(),
        text_expr: raw(src, text.span()).trim().to_string(),
        when: expr_when(src, when),
        body,
        span: *span,
        extent_end: end,
    })
}

fn find_talk_at<'a>(
    file: &'a uw_core::ast::File,
    src: &str,
    line: usize,
) -> Option<TalkExtract> {
    for item in &file.items {
        if let Some(t) = extract_talk(src, item) {
            if line_at(src, t.span.start) == line {
                return Some(t);
            }
        }
    }
    None
}

struct OverrideExtract {
    target: String,
    text_display: Option<String>,
    when: Option<String>,
    disable: bool,
    body: Option<String>,
    span: Span,
    extent_end: usize,
}

fn extract_override(src: &str, item: &Item) -> Option<OverrideExtract> {
    let Item::Override {
        target,
        index,
        text,
        when,
        disable,
        body,
        span,
        record,
        ..
    } = item
    else {
        return None;
    };
    if record.is_some() {
        return None;
    }
    let (start, end) = decl_extent(src, *span);
    let target_text = match index {
        Some((n, _)) => format!("{}[{}]", path_text(target), n),
        None => path_text(target),
    };
    Some(OverrideExtract {
        target: target_text,
        text_display: text.as_ref().map(|e| expr_display(src, e)),
        when: expr_when(src, when),
        disable: *disable,
        body: body.as_ref().map(|_| block_inner(src, start, end).unwrap_or_default()),
        span: *span,
        extent_end: end,
    })
}

/// Searches every `.uw` file for a code `override <target>` declaration.
fn find_override_in_project(
    root: &Path,
    target: &str,
) -> Result<Vec<(String, PathBuf, String, OverrideExtract)>, String> {
    let canon = root.canonicalize().map_err(|e| format!("{}: {e}", root.display()))?;
    let mut out = Vec::new();
    for (rel, abs) in collect_uw_files(&canon) {
        let Some(content) = read_text_capped(&abs, 4 * 1024 * 1024) else {
            continue;
        };
        let Ok(file) = parse_file(&rel, &content) else {
            continue;
        };
        for item in &file.items {
            if let Some(o) = extract_override(&content, item) {
                if o.target == target {
                    out.push((rel.clone(), abs.clone(), content.clone(), o));
                }
            }
        }
    }
    Ok(out)
}

fn find_menu_at<'a>(
    file: &'a uw_core::ast::File,
    src: &str,
    line: usize,
) -> Option<(&'a Item, Span, usize, usize)> {
    for item in &file.items {
        if let Item::Menu { span, .. } = item {
            if line_at(src, span.start) == line {
                let (s, e) = decl_extent(src, *span);
                return Some((item, *span, s, e));
            }
        }
    }
    None
}

fn menu_indent(src: &str, offset: usize) -> String {
    let line_start = src[..offset].rfind('\n').map(|p| p + 1).unwrap_or(0);
    src[line_start..offset]
        .chars()
        .take_while(|c| *c == ' ' || *c == '\t')
        .collect()
}

fn menu_close_brace(src: &str, item_span: Span) -> Option<usize> {
    let end = item_span.end.min(src.len());
    let close = end.checked_sub(1)?;
    if src.as_bytes().get(close) == Some(&b'}') {
        Some(close)
    } else {
        src[..end].rfind('}')
    }
}

fn insert_into_menu_before_close(src: &str, menu_span: Span, block: &str) -> Result<String, String> {
    let close = menu_close_brace(src, menu_span).ok_or_else(|| "Menunun kapanis '}' bulunamadi".to_string())?;
    let indent = menu_indent(src, menu_span.start);
    let child_indent = format!("{indent}    ");
    let reindented = reindent(block, &child_indent);
    let line_start = src[..close].rfind('\n').map(|p| p + 1).unwrap_or(0);
    let before_close = &src[line_start..close];
    if before_close.trim().is_empty() {
        Ok(format!(
            "{}{}\n{}{}",
            &src[..line_start],
            reindented.trim_end(),
            indent,
            &src[close..]
        ))
    } else {
        Ok(format!(
            "{}\n{}\n{}{}{}",
            &src[..close].trim_end_matches([' ', '\t']),
            reindented.trim_end(),
            indent,
            "",
            &src[close..]
        ))
    }
}

fn insert_field_into_menu(src: &str, item_span: Span, field_line: &str) -> Result<String, String> {
    let open = find_outside(src, item_span.start, item_span.end, b'{')
        .ok_or_else(|| "Menu acilis '{' bulunamadi".to_string())?;
    let indent = menu_indent(src, item_span.start);
    let child_indent = format!("{indent}    ");
    let after = &src[open + 1..];
    let insertion = if after.starts_with("\r\n") {
        format!("\r\n{child_indent}{field_line}")
    } else if after.starts_with('\n') {
        format!("\n{child_indent}{field_line}")
    } else {
        format!("\n{child_indent}{field_line}\n{indent}")
    };
    Ok(format!("{}{}{}", &src[..open + 1], insertion, after))
}

fn compute_new_content(root: &Path, rel: &str, content: &str, edit: &Value) -> Result<String, String> {
    let kind = str_field(edit, "kind").unwrap_or_default();
    match kind.as_str() {
        "dialog.add_line" => {
            let from = str_field(edit, "from").unwrap_or_default();
            let to = str_field(edit, "to").unwrap_or_default();
            if !is_ident(&from) || !is_ident(&to) {
                return Err("Durum adlari ASCII harf/rakam/_ olmali (or. start -> lord_pretalk)".to_string());
            }
            let player = edit.get("player").and_then(Value::as_bool).unwrap_or(false);
            let text = str_field(edit, "text").unwrap_or_default();
            let when = str_field(edit, "when");
            let body = str_field(edit, "body").unwrap_or_default();
            let decl = gen_talk_expr(player, &from, &to, &quote(&text), when.as_deref(), &body);
            let file = parse_file(rel, content)?;
            if let Some(after) = edit.get("afterOrigin") {
                let af = after.get("file").and_then(Value::as_str).unwrap_or(rel);
                let aline = after.get("line").and_then(Value::as_u64).unwrap_or(0) as usize;
                if af != rel {
                    return Err("P0'da satir yalniz ayni dosyaya eklenebilir".to_string());
                }
                let target = find_talk_at(&file, content, aline)
                    .ok_or_else(|| format!("Eklenecek satirin capasi bulunamadi (satir {aline})"))?;
                Ok(insert_after_offset(content, target.extent_end, &decl))
            } else {
                let mut last_end = None;
                for item in &file.items {
                    if let Some(t) = extract_talk(content, item) {
                        last_end = Some(last_end.map_or(t.extent_end, |m: usize| m.max(t.extent_end)));
                    }
                }
                if let Some(end) = last_end {
                    Ok(insert_after_offset(content, end, &decl))
                } else {
                    Ok(append_decl(content, &decl))
                }
            }
        }
        "dialog.edit_line" => {
            let (file_rel, line) = origin_of(edit)?;
            if file_rel != rel {
                return Err("Satir duzenleme yalniz hedef dosyada yapilir".to_string());
            }
            let file = parse_file(rel, content)?;
            let existing = find_talk_at(&file, content, line)
                .ok_or_else(|| format!("Satir {line} bir talk/reply satiri degil - yazma iptal (satirlar kaymis olabilir)"))?;
            if let Some(exp) = edit.get("expected") {
                let ef = exp.get("from").and_then(Value::as_str).unwrap_or(&existing.from);
                let et = exp.get("to").and_then(Value::as_str).unwrap_or(&existing.to);
                let ep = exp.get("player").and_then(Value::as_bool).unwrap_or(existing.player);
                if ef != existing.from || et != existing.to || ep != existing.player {
                    return Err(format!(
                        "Satir {line} beklenen konusma satiri degil ({} -> {}) - yazma iptal",
                        ef, et
                    ));
                }
            }
            let to = str_field(edit, "to").unwrap_or_else(|| existing.to.clone());
            if !is_ident(&to) {
                return Err(format!("Gecersiz hedef durum '{}'", to));
            }
            let text_expr = match edit.get("text").and_then(Value::as_str) {
                Some(t) => quote(t),
                None => existing.text_expr.clone(),
            };
            let when = match patch_field(edit, "when") {
                Patch::Keep => existing.when.clone(),
                Patch::Clear => None,
                Patch::Set(w) => Some(w),
            };
            let body = match patch_field(edit, "body") {
                Patch::Keep => existing.body.clone(),
                Patch::Clear => String::new(),
                Patch::Set(b) => b,
            };
            let decl = gen_talk_expr(existing.player, &existing.from, &to, &text_expr, when.as_deref(), &body);
            Ok(apply_splice(content, existing.span.start, existing.extent_end, &decl))
        }
        "dialog.delete_line" => {
            let (file_rel, line) = origin_of(edit)?;
            if file_rel != rel {
                return Err("Satir silme yalniz hedef dosyada yapilir".to_string());
            }
            let file = parse_file(rel, content)?;
            let existing = find_talk_at(&file, content, line)
                .ok_or_else(|| format!("Satir {line} bir talk/reply satiri degil - silme iptal"))?;
            if let Some(exp) = edit.get("expected") {
                let ef = exp.get("from").and_then(Value::as_str).unwrap_or(&existing.from);
                let et = exp.get("to").and_then(Value::as_str).unwrap_or(&existing.to);
                let ep = exp.get("player").and_then(Value::as_bool).unwrap_or(existing.player);
                if ef != existing.from || et != existing.to || ep != existing.player {
                    return Err(format!("Satir {line} beklenen satir degil - silme iptal"));
                }
            }
            Ok(remove_decl(content, existing.span.start, existing.extent_end))
        }
        "dialog.move_line" => {
            let (file_rel, line) = origin_of(edit)?;
            if file_rel != rel {
                return Err("Satir tasima yalniz hedef dosyada yapilir".to_string());
            }
            let dir = str_field(edit, "direction").unwrap_or_default();
            if dir != "up" && dir != "down" {
                return Err("Yon 'up' ya da 'down' olmali".to_string());
            }
            let file = parse_file(rel, content)?;
            let target = find_talk_at(&file, content, line)
                .ok_or_else(|| format!("Satir {line} bir talk/reply satiri degil - tasima iptal"))?;
            if let Some(exp) = edit.get("expected") {
                let ef = exp.get("from").and_then(Value::as_str).unwrap_or(&target.from);
                let et = exp.get("to").and_then(Value::as_str).unwrap_or(&target.to);
                let ep = exp.get("player").and_then(Value::as_bool).unwrap_or(target.player);
                if ef != target.from || et != target.to || ep != target.player {
                    return Err(format!("Satir {line} beklenen satir degil - tasima iptal"));
                }
            }
            let mut same: Vec<TalkExtract> = file
                .items
                .iter()
                .filter_map(|it| extract_talk(content, it))
                .filter(|t| t.from == target.from)
                .collect();
            same.sort_by_key(|t| t.span.start);
            let Some(pos) = same.iter().position(|t| t.span.start == target.span.start) else {
                return Err("Tasinan satir bulunamadi".to_string());
            };
            let other_pos = if dir == "up" {
                pos.checked_sub(1)
            } else if pos + 1 < same.len() {
                Some(pos + 1)
            } else {
                None
            };
            let Some(other_pos) = other_pos else {
                return Err(format!(
                    "'{}' durumunda bu dosyada {} yonunde baska UW satiri yok",
                    target.from,
                    if dir == "up" { "yukari" } else { "asagi" }
                ));
            };
            let a = &same[pos];
            let b = &same[other_pos];
            let (first, second) = if a.span.start < b.span.start { (a, b) } else { (b, a) };
            let first_text = &content[first.span.start..first.extent_end];
            let second_text = &content[second.span.start..second.extent_end];
            let mut out = String::with_capacity(content.len());
            out.push_str(&content[..first.span.start]);
            out.push_str(second_text);
            out.push_str(&content[first.extent_end..second.span.start]);
            out.push_str(first_text);
            out.push_str(&content[second.extent_end..]);
            Ok(out)
        }
        "dialog.override_native" => {
            let state = str_field(edit, "state").unwrap_or_default();
            if !is_ident(&state) {
                return Err(format!("Gecersiz diyalog durumu '{}'", state));
            }
            let index = edit
                .get("index")
                .and_then(Value::as_u64)
                .ok_or_else(|| "dialog.<durum>[n] icin n eksik".to_string())?;
            let mode = str_field(edit, "mode").unwrap_or_else(|| "edit".to_string());
            let target = format!("dialog.{state}[{index}]");
            let existing = find_override_in_project(root, &target)?;
            if let Some((other_file, _, _, _)) = existing.iter().find(|(f, _, _, _)| f != &rel) {
                return Err(format!(
                    "Bu Native satir zaten tanimli: {other_file} (ikinci override yazilmaz)"
                ));
            }
            let current = existing.into_iter().next();
            let prev_body = current.as_ref().and_then(|(_, _, _, o)| o.body.clone());
            let prev_text = current.as_ref().and_then(|(_, _, _, o)| o.text_display.clone());
            let prev_when = current.as_ref().and_then(|(_, _, _, o)| o.when.clone());
            if mode == "remove" {
                return match current {
                    Some((_, _, c, o)) if c == content => {
                        Ok(remove_decl(content, o.span.start, o.extent_end))
                    }
                    _ => Err("Kaldirilacak override bulunamadi".to_string()),
                };
            }
            if mode == "disable" {
                let decl = format!("override {target} when false");
                return Ok(match current {
                    Some((_, _, c, o)) if c == content => {
                        apply_splice(content, o.span.start, o.extent_end, &decl)
                    }
                    _ => append_decl(content, &decl),
                });
            }
            let text = match edit.get("text").and_then(Value::as_str) {
                Some(t) => Some(t.to_string()),
                None => prev_text,
            };
            let when = match patch_field(edit, "when") {
                Patch::Keep => prev_when,
                Patch::Clear => None,
                Patch::Set(w) => Some(w),
            };
            let mut body = match patch_field(edit, "body") {
                Patch::Keep => prev_body,
                Patch::Clear => None,
                Patch::Set(b) => Some(b),
            };
            if mode == "wrap" {
                let b = body.unwrap_or_default();
                body = Some(if b.contains("native()") {
                    b
                } else if b.trim().is_empty() {
                    "native()".to_string()
                } else {
                    format!("native()\n{}", b)
                });
            }
            if body.as_deref().is_some_and(|b| b.trim().is_empty()) {
                body = None;
            }
            let decl = gen_override(&target, text.as_deref(), when.as_deref(), false, body.as_deref());
            Ok(match current {
                Some((_, _, c, o)) if c == content => {
                    apply_splice(content, o.span.start, o.extent_end, &decl)
                }
                _ => append_decl(content, &decl),
            })
        }
        "menu.create" => {
            let name = str_field(edit, "name").unwrap_or_default();
            let text = str_field(edit, "text").unwrap_or_default();
            let flags: Vec<String> = edit
                .get("flags")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
                .unwrap_or_default();
            let color = str_field(edit, "textColor");
            let color = match color {
                Some(c) => normalize_color(&c)?,
                None => None,
            };
            let mesh_name = str_field(edit, "meshName");
            let background = str_field(edit, "backgroundMesh");
            let options = edit
                .get("options")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let decl = gen_menu(
                &name,
                &text,
                &flags,
                color.as_deref(),
                mesh_name.as_deref(),
                background.as_deref(),
                &options,
            )?;
            Ok(append_decl(content, &decl))
        }
        "menu.edit_text" => {
            let target = edit.get("target").ok_or_else(|| "target eksik".to_string())?;
            let text = str_field(edit, "text").unwrap_or_default();
            let scope = str_field(target, "scope").unwrap_or_default();
            if scope == "project" {
                let (file_rel, line) = origin_of(target)?;
                if file_rel != rel {
                    return Err("Menu yalniz hedef dosyada duzenlenir".to_string());
                }
                let file = parse_file(rel, content)?;
                let (item, span, _, _) = find_menu_at(&file, content, line)
                    .ok_or_else(|| format!("Satir {line} bir menu degil - yazma iptal"))?;
                let Item::Menu { fields, .. } = item else { unreachable!() };
                if let Some((_, expr)) = fields.iter().find(|(n, _)| n.text == "text") {
                    let sp = expr.span();
                    return Ok(apply_splice(content, sp.start, sp.end, &quote(&text)));
                }
                insert_field_into_menu(content, span, &format!("text = {}", quote(&text)))
            } else {
                let menu = str_field(target, "menu").unwrap_or_default();
                if !is_ident(&menu) {
                    return Err(format!("Gecersiz menu adi '{menu}'"));
                }
                let target_name = format!("menu.{menu}");
                let existing = find_override_in_project(root, &target_name)?;
                if let Some((other_file, _, _, _)) = existing.iter().find(|(f, _, _, _)| f != &rel) {
                    return Err(format!("Bu menu zaten ezilmis: {other_file}"));
                }
                if let Some((_, _, c, o)) = existing.into_iter().next() {
                    if c == content {
                        let decl = gen_override(
                            &target_name,
                            Some(&text),
                            o.when.as_deref(),
                            o.disable,
                            o.body.as_deref(),
                        );
                        return Ok(apply_splice(content, o.span.start, o.extent_end, &decl));
                    }
                }
                let decl = gen_override(&target_name, Some(&text), None, false, None);
                Ok(append_decl(content, &decl))
            }
        }
        "menu.edit_flags" => {
            let target = edit.get("target").ok_or_else(|| "target eksik".to_string())?;
            let (file_rel, line) = origin_of(target)?;
            if file_rel != rel {
                return Err("Menu yalniz hedef dosyada duzenlenir".to_string());
            }
            let flags: Vec<String> = edit
                .get("flags")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
                .unwrap_or_default();
            let color_raw = str_field(edit, "textColor");
            let color = match color_raw {
                Some(c) => normalize_color(&c)?,
                None => None,
            };
            let file = parse_file(rel, content)?;
            let (item, span, _, _) = find_menu_at(&file, content, line)
                .ok_or_else(|| format!("Satir {line} bir menu degil - yazma iptal"))?;
            let Item::Menu { fields, .. } = item else { unreachable!() };
            let existing = fields.iter().find(|(n, _)| n.text == "flags");
            let expr = gen_flags_expr(&flags, color.as_deref());
            if let Some((fname, fexpr)) = existing {
                let sp = fexpr.span();
                return match expr {
                    Some(e) => Ok(apply_splice(content, sp.start, sp.end, &e)),
                    None => {
                        let bytes = content.as_bytes();
                        let mut e = sp.end;
                        while e < bytes.len() && bytes[e] != b'\n' {
                            e += 1;
                        }
                        Ok(remove_decl(content, fname.span.start, e))
                    }
                };
            }
            match expr {
                Some(e) => insert_field_into_menu(content, span, &format!("flags = {e}")),
                None => Ok(content.to_string()),
            }
        }
        "menu.set_background" => {
            let target = edit.get("target").ok_or_else(|| "target eksik".to_string())?;
            let mesh_raw = str_field(edit, "mesh");
            let mesh = mesh_raw
                .as_deref()
                .map(|m| m.trim().trim_start_matches("mesh.").to_string())
                .filter(|m| !m.is_empty());
            if let Some(m) = &mesh {
                if !is_ident(m) {
                    return Err(format!("Gecersiz arka plan mesh adi '{m}'"));
                }
            }
            let scope = str_field(target, "scope").unwrap_or_default();
            let update_body = |body: &str| -> String {
                let mut lines: Vec<String> = body
                    .lines()
                    .filter(|l| !l.trim_start().starts_with("game.background_mesh"))
                    .map(|l| l.to_string())
                    .collect();
                if let Some(m) = &mesh {
                    lines.push(format!("game.background_mesh = mesh.{m}"));
                }
                // Drop leading/trailing blank lines.
                while lines.first().is_some_and(|l| l.trim().is_empty()) {
                    lines.remove(0);
                }
                while lines.last().is_some_and(|l| l.trim().is_empty()) {
                    lines.pop();
                }
                lines.join("\n")
            };
            if scope == "project" {
                let (file_rel, line) = origin_of(target)?;
                if file_rel != rel {
                    return Err("Menu yalniz hedef dosyada duzenlenir".to_string());
                }
                let file = parse_file(rel, content)?;
                let (item, span, _, _) = find_menu_at(&file, content, line)
                    .ok_or_else(|| format!("Satir {line} bir menu degil - yazma iptal"))?;
                let Item::Menu { handlers, .. } = item else { unreachable!() };
                let enter = handlers
                    .iter()
                    .find(|h| h.event.parts.len() == 1 && h.event.parts[0].text == "enter");
                if let Some(h) = enter {
                    let (hs, he) = decl_extent(content, h.span);
                    let old_body = block_inner(content, hs, he).unwrap_or_default();
                    let new_body = update_body(&old_body);
                    let open = find_outside(content, hs, he, b'{').ok_or_else(|| "on enter blogu bulunamadi".to_string())?;
                    let close = brace_match(content, open).ok_or_else(|| "on enter kapanisi bulunamadi".to_string())?;
                    if new_body.is_empty() {
                        return Ok(remove_decl(content, hs, he));
                    }
                    let base = format!("{}    ", menu_indent(content, h.span.start));
                    let replacement = format!("\n{}{}", reindent(&new_body, &base), menu_indent(content, h.span.start));
                    return Ok(apply_splice(content, open + 1, close, &replacement));
                }
                let Some(m) = mesh else {
                    return Ok(content.to_string());
                };
                let block = format!("on enter {{\n    game.background_mesh = mesh.{m}\n}}");
                insert_into_menu_before_close(content, span, &block)
            } else {
                let menu = str_field(target, "menu").unwrap_or_default();
                if !is_ident(&menu) {
                    return Err(format!("Gecersiz menu adi '{menu}'"));
                }
                // Find existing `on menu.<m>.enter` hooks across the project.
                let canon = root.canonicalize().map_err(|e| format!("{}: {e}", root.display()))?;
                let mut found: Option<(String, String, SpanlessHook)> = None;
                for (frel, abs) in collect_uw_files(&canon) {
                    let Some(c) = read_text_capped(&abs, 4 * 1024 * 1024) else { continue };
                    let Ok(f) = parse_file(&frel, &c) else { continue };
                    for item in &f.items {
                        if let Item::On { event, span, .. } = item {
                            let parts: Vec<&str> = event.parts.iter().map(|p| p.text.as_str()).collect();
                            if parts.as_slice() == ["menu", menu.as_str(), "enter"] {
                                let (hs, he) = decl_extent(&c, *span);
                                let body = block_inner(&c, hs, he).unwrap_or_default();
                                found = Some((
                                    frel.clone(),
                                    c.clone(),
                                    SpanlessHook {
                                        start: span.start,
                                        end: he,
                                        body,
                                        line: line_at(&c, span.start),
                                    },
                                ));
                                break;
                            }
                        }
                    }
                    if found.is_some() {
                        break;
                    }
                }
                if let Some((hook_file, _hook_content, hook)) = found {
                    if hook_file != rel {
                        return Err(format!("Bu menu kancasi baska dosyada: {hook_file}:{}", hook.line));
                    }
                    let new_body = update_body(&hook.body);
                    if new_body.is_empty() {
                        return Ok(remove_decl(content, hook.start, hook.end));
                    }
                    let open = find_outside(content, hook.start, hook.end, b'{')
                        .ok_or_else(|| "menu kancasi blogu bulunamadi".to_string())?;
                    let close = brace_match(content, open).ok_or_else(|| "menu kancasi kapanisi bulunamadi".to_string())?;
                    let base = format!("{}    ", menu_indent(content, hook.start));
                    let replacement = format!("\n{}{}", reindent(&new_body, &base), menu_indent(content, hook.start));
                    return Ok(apply_splice(content, open + 1, close, &replacement));
                }
                let Some(m) = mesh else {
                    return Ok(content.to_string());
                };
                let decl = format!(
                    "on menu.{}.enter {{\n    game.background_mesh = mesh.{}\n}}",
                    menu, m
                );
                Ok(append_decl(content, &decl))
            }
        }
        "menu.add_option" => {
            let target = edit.get("target").ok_or_else(|| "target eksik".to_string())?;
            let option_id = str_field(edit, "optionId").unwrap_or_default();
            if !is_ident(&option_id) {
                return Err(format!("Gecersiz secenek kimligi '{option_id}'"));
            }
            let text = str_field(edit, "text").unwrap_or_default();
            let when = str_field(edit, "when");
            let body = str_field(edit, "body").unwrap_or_default();
            let place = edit.get("place").cloned().unwrap_or(Value::Null);
            let pkind = str_field(&place, "kind").unwrap_or_default();
            let anchor = str_field(&place, "anchor");
            let scope = str_field(target, "scope").unwrap_or_default();
            if scope == "project" {
                let (file_rel, line) = origin_of(target)?;
                if file_rel != rel {
                    return Err("Menu yalniz hedef dosyada duzenlenir".to_string());
                }
                let file = parse_file(rel, content)?;
                let (item, _span, _, _) = find_menu_at(&file, content, line)
                    .ok_or_else(|| format!("Satir {line} bir menu degil - yazma iptal"))?;
                let Item::Menu { options, .. } = item else { unreachable!() };
                if options.iter().any(|o| o.id.text == option_id) {
                    return Err(format!("Bu menude '{option_id}' secenegi zaten var"));
                }
                let block = gen_menu_option("option", &option_id, &text, when.as_deref(), &body);
                let anchor = if pkind == "before" || pkind == "after" {
                    let Some(a) = anchor.as_deref() else {
                        return Err("before/after icin capa secenek gerekli".to_string());
                    };
                    let target_opt = options
                        .iter()
                        .find(|o| o.id.text == a)
                        .ok_or_else(|| format!("Capa secenek bulunamadi: {a}"))?;
                    Some((target_opt.span, pkind == "before"))
                } else {
                    None
                };
                if let Some((anchor_span, before)) = anchor {
                    let (as_, ae) = decl_extent(content, anchor_span);
                    let offset = if before { as_ } else { ae };
                    let indent = menu_indent(content, anchor_span.start);
                    let rendered = reindent(&block, &indent);
                    if before {
                        let line_start = content[..offset].rfind('\n').map(|p| p + 1).unwrap_or(0);
                        Ok(format!(
                            "{}{}{}",
                            &content[..line_start],
                            format!("{rendered}\n"),
                            &content[line_start..]
                        ))
                    } else {
                        let mut at = offset;
                        let bytes = content.as_bytes();
                        while at < bytes.len() && bytes[at] != b'\n' {
                            at += 1;
                        }
                        let tail = if at < bytes.len() { &content[at + 1..] } else { "" };
                        let prefix = if at < bytes.len() { &content[..=at] } else { content };
                        Ok(format!("{}{}\n{}", prefix, rendered, tail))
                    }
                } else {
                    insert_into_menu_before_close(content, _span, &block)
                }
            } else {
                let menu = str_field(target, "menu").unwrap_or_default();
                if !is_ident(&menu) {
                    return Err(format!("Gecersiz menu adi '{menu}'"));
                }
                let decl = if pkind == "before" || pkind == "after" {
                    let Some(a) = anchor.as_deref().filter(|a| is_ident(a)) else {
                        return Err("before/after icin gecerli capa secenek adi gerekli".to_string());
                    };
                    let mut head = format!("new menu.{menu}.{option_id} {pkind} menu.{menu}.{a}");
                    if let Some(w) = when.as_deref().map(str::trim).filter(|w| !w.is_empty()) {
                        head.push_str(&format!(" when {w}"));
                    }
                    let mut out = format!("{head} {{\n    text = {}\n", quote(&text));
                    if !body.trim().is_empty() {
                        out.push_str("    on pick {\n");
                        out.push_str(&reindent(&body, "        "));
                        out.push_str("    }\n");
                    }
                    out.push('}');
                    out
                } else {
                    gen_menu_option("option", &option_id, &text, when.as_deref(), &body)
                };
                if pkind == "before" || pkind == "after" {
                    Ok(append_decl(content, &decl))
                } else {
                    let block = format!("extend menu.{menu} {{\n{}\n}}", reindent(&decl, "    "));
                    Ok(append_decl(content, &block))
                }
            }
        }
        "menu.edit_option" => {
            let (file_rel, line) = origin_of(edit)?;
            if file_rel != rel {
                return Err("Secenek yalniz hedef dosyada duzenlenir".to_string());
            }
            let file = parse_file(rel, content)?;
            // 1) Option inside a project `menu` item.
            for item in &file.items {
                if let Item::Menu { options, .. } = item {
                    for opt in options {
                        if line_at(content, opt.span.start) == line {
                            let expected = edit.get("expected");
                            let em = expected.and_then(|e| e.get("menu")).and_then(Value::as_str);
                            if let (Some(em), Item::Menu { name, .. }) = (em, item) {
                                if name.text != em {
                                    return Err(format!("Satir {line} beklenen menude degil ({em})"));
                                }
                            }
                            let text = match edit.get("text").and_then(Value::as_str) {
                                Some(t) => t.to_string(),
                                None => expr_display(content, &opt.text),
                            };
                            let when = match patch_field(edit, "when") {
                                Patch::Keep => expr_when(content, &opt.when),
                                Patch::Clear => None,
                                Patch::Set(w) => Some(w),
                            };
                            let (os, oe) = decl_extent(content, opt.span);
                            let body = match patch_field(edit, "body") {
                                Patch::Keep => block_inner(content, os, oe).unwrap_or_default(),
                                Patch::Clear => String::new(),
                                Patch::Set(b) => b,
                            };
                            let block = gen_menu_option("option", &opt.id.text, &text, when.as_deref(), &body);
                            let out = apply_splice(content, opt.span.start, oe, &block);
                            // Optional reorder within the menu: remove the edited block,
                            // re-parse, then insert it before/after the anchor option.
                            if let Some(place) = edit.get("place").filter(|p| !p.is_null()) {
                                let pkind = str_field(place, "kind").unwrap_or_default();
                                if pkind == "before" || pkind == "after" {
                                    let anchor = str_field(place, "anchor").unwrap_or_default();
                                    if anchor != opt.id.text && options.iter().any(|o| o.id.text == anchor) {
                                        let removed = remove_decl(&out, opt.span.start, opt.span.start + block.len());
                                        let parsed2 = parse_file(rel, &removed)?;
                                        let mut moved = removed.clone();
                                        if let Some(Item::Menu { options: opts2, .. }) = parsed2.items.iter().find(|i| matches!(i, Item::Menu { .. })) {
                                            if let Some(a2) = opts2.iter().find(|o| o.id.text == anchor) {
                                                let (as2, ae2) = decl_extent(&removed, a2.span);
                                                let indent = menu_indent(&removed, a2.span.start);
                                                let rendered = reindent(&block, &indent);
                                                if pkind == "after" {
                                                    let mut at = ae2;
                                                    let bytes = removed.as_bytes();
                                                    while at < bytes.len() && bytes[at] != b'\n' { at += 1; }
                                                    if at < bytes.len() {
                                                        moved = format!("{}{}\n{}", &removed[..=at], rendered, &removed[at + 1..]);
                                                    } else {
                                                        moved = format!("{}{}\n", removed, rendered);
                                                    }
                                                } else {
                                                    let ls = removed[..as2].rfind('\n').map(|p| p + 1).unwrap_or(0);
                                                    moved = format!("{}{}\n{}", &removed[..ls], rendered, &removed[ls..]);
                                                }
                                            }
                                        }
                                        return Ok(moved);
                                    }
                                }
                            }
                            return Ok(out);
                        }
                    }
                }
            }
            // 2) Option of an `extend` / `new menu.m.o` item.
            for item in &file.items {
                if let Item::Extend { target, options, span } = item {
                    for opt in options {
                        if line_at(content, opt.span.start) != line {
                            continue;
                        }
                        let parts: Vec<&str> = target.parts.iter().map(|p| p.text.as_str()).collect();
                        let menu = parts.get(1).copied().unwrap_or("");
                        if let Some(exp) = edit.get("expected") {
                            if let Some(em) = exp.get("menu").and_then(Value::as_str) {
                                if em != menu {
                                    return Err(format!("Satir {line} beklenen menude degil ({em})"));
                                }
                            }
                            if let Some(eo) = exp.get("optionId").and_then(Value::as_str) {
                                if eo != opt.id.text {
                                    return Err(format!("Satir {line} beklenen secenek degil ({eo})"));
                                }
                            }
                        }
                        let text = match edit.get("text").and_then(Value::as_str) {
                            Some(t) => t.to_string(),
                            None => expr_display(content, &opt.text),
                        };
                        let when = match patch_field(edit, "when") {
                            Patch::Keep => expr_when(content, &opt.when),
                            Patch::Clear => None,
                            Patch::Set(w) => Some(w),
                        };
                        let (os, oe) = decl_extent(content, opt.span);
                        let body = match patch_field(edit, "body") {
                            Patch::Keep => block_inner(content, os, oe).unwrap_or_default(),
                            Patch::Clear => String::new(),
                            Patch::Set(b) => b,
                        };
                        let raw_start = content[span.start.min(content.len())..].trim_start();
                        let is_new = raw_start.starts_with("new ");
                        let place = match edit.get("place") {
                            Some(p) if !p.is_null() => {
                                let pk = str_field(p, "kind").unwrap_or_default();
                                if pk == "before" || pk == "after" {
                                    let a = str_field(p, "anchor").unwrap_or_default();
                                    Some((pk, a))
                                } else {
                                    None
                                }
                            }
                            _ => match &opt.place {
                                OptionPlace::Before(path) => Some(("before".to_string(), path.parts.last().map(|p| p.text.clone()).unwrap_or_default())),
                                OptionPlace::After(path) => Some(("after".to_string(), path.parts.last().map(|p| p.text.clone()).unwrap_or_default())),
                                OptionPlace::End => None,
                            },
                        };
                        if is_new {
                            let mut head = format!("new menu.{menu}.{}", opt.id.text);
                            if let Some((pk, a)) = &place {
                                if !a.is_empty() {
                                    head.push_str(&format!(" {pk} menu.{menu}.{a}"));
                                }
                            }
                            if let Some(w) = when.as_deref() {
                                head.push_str(&format!(" when {w}"));
                            }
                            let mut out = format!("{head} {{\n    text = {}\n", quote(&text));
                            if !body.trim().is_empty() {
                                out.push_str("    on pick {\n");
                                out.push_str(&reindent(&body, "        "));
                                out.push_str("    }\n");
                            }
                            out.push('}');
                            return Ok(apply_splice(content, span.start, span.end, &out));
                        }
                        let block = gen_menu_option("option", &opt.id.text, &text, when.as_deref(), &body);
                        return Ok(apply_splice(content, opt.span.start, oe, &block));
                    }
                }
            }
            Err(format!("Satir {line} bir proje menu secenegi degil - yazma iptal"))
        }
        "menu.delete_option" => {
            let (file_rel, line) = origin_of(edit)?;
            if file_rel != rel {
                return Err("Secenek yalniz hedef dosyada silinir".to_string());
            }
            let file = parse_file(rel, content)?;
            for item in &file.items {
                if let Item::Menu { options, .. } = item {
                    for opt in options {
                        if line_at(content, opt.span.start) == line
                            && edit
                                .get("expected")
                                .and_then(|e| e.get("optionId"))
                                .and_then(Value::as_str)
                                .is_none_or(|id| id == opt.id.text)
                        {
                            let (os, oe) = decl_extent(content, opt.span);
                            return Ok(remove_decl(content, os, oe));
                        }
                    }
                }
            }
            for item in &file.items {
                if let Item::Extend { options, span, .. } = item {
                    for opt in options {
                        if line_at(content, opt.span.start) == line
                            && edit
                                .get("expected")
                                .and_then(|e| e.get("optionId"))
                                .and_then(Value::as_str)
                                .is_none_or(|id| id == opt.id.text)
                        {
                            if options.len() == 1 {
                                return Ok(remove_decl(content, span.start, span.end));
                            }
                            let (os, oe) = decl_extent(content, opt.span);
                            return Ok(remove_decl(content, os, oe));
                        }
                    }
                }
            }
            Err(format!("Satir {line} bir proje menu secenegi degil - silme iptal"))
        }
        "menu.override_native_option" => {
            let menu = str_field(edit, "menu").unwrap_or_default();
            let option_id = str_field(edit, "optionId").unwrap_or_default();
            if !is_ident(&menu) || !is_ident(&option_id) {
                return Err("Gecersiz menu/secenek adi".to_string());
            }
            let mode = str_field(edit, "mode").unwrap_or_else(|| "edit".to_string());
            let target = format!("menu.{menu}.{option_id}");
            let existing = find_override_in_project(root, &target)?;
            if let Some((other_file, _, _, _)) = existing.iter().find(|(f, _, _, _)| f != &rel) {
                return Err(format!("Bu Native secenek zaten tanimli: {other_file}"));
            }
            let current = existing.into_iter().next();
            if mode == "remove" {
                return match current {
                    Some((_, _, _, o)) => Ok(remove_decl(content, o.span.start, o.extent_end)),
                    None => Err("Kaldirilacak override bulunamadi".to_string()),
                };
            }
            if mode == "disable" {
                let decl = format!("override {target} when false");
                return Ok(match current {
                    Some((_, _, _, o)) => apply_splice(content, o.span.start, o.extent_end, &decl),
                    None => append_decl(content, &decl),
                });
            }
            let prev_body = current.as_ref().and_then(|(_, _, _, o)| o.body.clone());
            let prev_text = current.as_ref().and_then(|(_, _, _, o)| o.text_display.clone());
            let prev_when = current.as_ref().and_then(|(_, _, _, o)| o.when.clone());
            let text = match edit.get("text").and_then(Value::as_str) {
                Some(t) => Some(t.to_string()),
                None => prev_text,
            };
            let when = match patch_field(edit, "when") {
                Patch::Keep => prev_when,
                Patch::Clear => None,
                Patch::Set(w) => Some(w),
            };
            let mut body = match patch_field(edit, "body") {
                Patch::Keep => prev_body,
                Patch::Clear => None,
                Patch::Set(b) => Some(b),
            };
            if mode == "wrap" {
                let b = body.unwrap_or_default();
                body = Some(if b.contains("native()") {
                    b
                } else if b.trim().is_empty() {
                    "native()".to_string()
                } else {
                    format!("native()\n{}", b)
                });
            }
            if body.as_deref().is_some_and(|b| b.trim().is_empty()) {
                body = None;
            }
            let decl = gen_override(&target, text.as_deref(), when.as_deref(), false, body.as_deref());
            Ok(match current {
                Some((_, _, _, o)) => apply_splice(content, o.span.start, o.extent_end, &decl),
                None => append_decl(content, &decl),
            })
        }
        "menu.remove_override" => {
            let target = edit.get("target").ok_or_else(|| "target eksik".to_string())?;
            if str_field(target, "scope").as_deref() != Some("native") {
                return Err("Yalniz Native menu baslik override'i kaldirilir".to_string());
            }
            let menu = str_field(target, "menu").unwrap_or_default();
            if !is_ident(&menu) {
                return Err(format!("Gecersiz menu adi '{menu}'"));
            }
            let target_name = format!("menu.{menu}");
            let existing = find_override_in_project(root, &target_name)?;
            let Some((rel2, _, _, o)) = existing.into_iter().next() else {
                return Err("Bu menude kaldirilacak baslik override'i yok".to_string());
            };
            if rel2 != rel {
                return Err(format!("Override baska dosyada: {rel2}"));
            }
            Ok(remove_decl(content, o.span.start, o.extent_end))
        }
        other => Err(format!("Bilinmeyen hikaye duzenlemesi: {other}")),
    }
}

// Helper for hook extraction; kept trivial so the patch above stays readable.
pub(crate) struct SpanlessHook {
    pub start: usize,
    pub end: usize,
    pub body: String,
    pub line: usize,
}

pub(crate) fn story_apply_inner(
    root: &str,
    edits: &[Value],
    expected: Option<&Value>,
) -> Result<Value, String> {
    if edits.is_empty() {
        return Err("Uygulanacak duzenleme yok".to_string());
    }
    let canon = resolve_root(root)?;
    let mut target_rel: Option<String> = None;
    for edit in edits {
        let kind = str_field(edit, "kind").unwrap_or_default();
        let file = match kind.as_str() {
            "dialog.edit_line" | "dialog.delete_line" | "dialog.move_line" | "menu.edit_option" | "menu.delete_option" => {
                origin_of(edit)?.0
            }
            "menu.edit_text" | "menu.edit_flags" | "menu.set_background" | "menu.add_option" | "menu.remove_override" => {
                let target = edit.get("target").ok_or_else(|| "target eksik".to_string())?;
                if str_field(target, "scope").as_deref() == Some("project") {
                    origin_of(target)?.0
                } else {
                    str_field(edit, "file").ok_or_else(|| {
                        "Native hedef icin hedef dosya (file) gerekli".to_string()
                    })?
                }
            }
            _ => str_field(edit, "file").ok_or_else(|| "Hedef dosya (file) eksik".to_string())?,
        };
        match &target_rel {
            Some(prev) if prev != &normalize_rel(&file)? => {
                return Err("P0'da tek kayit tek dosyaya yazar (coklu dosya P1)".to_string());
            }
            None => target_rel = Some(normalize_rel(&file)?),
            _ => {}
        }
    }
    let rel = target_rel.unwrap();
    let (canon, _norm, path) = resolve_uw_path(&canon, &rel)?;
    let existed = path.is_file();
    let old_bytes = if existed {
        std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?
    } else {
        Vec::new()
    };
    if let Some(exp) = expected {
        if let Some(want) = expected_hash(exp, &rel) {
            let have = story_sha256_hex(&old_bytes);
            let have = if existed { have } else { String::new() };
            if want != have {
                return Err(format!(
                    "Dosya diskte degismis (dis degisiklik): {rel}. Once Yenile'ye basin; yazma iptal edildi."
                ));
            }
        }
    }
    let old_content = String::from_utf8(old_bytes.clone())
        .map_err(|e| format!("Dosya UTF-8 degil ({}): {e}", path.display()))?;
    let mut content = old_content.clone();
    let mut last_kind = String::new();
    for edit in edits {
        content = compute_new_content(&canon, &rel, &content, edit)?;
        last_kind = str_field(edit, "kind").unwrap_or_default();
    }
    if content == old_content {
        return Err("Degisiklik yok; dosya yazilmadi".to_string());
    }
    parse_file(&rel, &content)?;
    let backup = if existed {
        Some(write_backup(&canon, &rel, &old_bytes, &last_kind)?)
    } else {
        None
    };
    atomic_write(&path, content.as_bytes())?;
    Ok(json!({
        "file": rel,
        "path": path.to_string_lossy(),
        "created": !existed,
        "backup": backup,
        "bytesBefore": old_bytes.len(),
        "bytesAfter": content.len(),
        "sha256": story_sha256_hex(content.as_bytes()),
    }))
}

pub(crate) fn story_backups_inner(root: &str, file: Option<&str>) -> Result<Value, String> {
    let canon = resolve_root(root)?;
    let mut manifest = backup_manifest(&canon);
    if let Some(f) = file {
        let norm = normalize_rel(f)?;
        if let Some(entries) = manifest.get_mut("entries").and_then(Value::as_array_mut) {
            entries.retain(|e| e.get("file").and_then(Value::as_str) == Some(norm.as_str()));
        }
    }
    Ok(manifest)
}

pub(crate) fn story_restore_backup_inner(root: &str, file: &str, backup: &str) -> Result<Value, String> {
    let canon = resolve_root(root)?;
    let rel = normalize_rel(file)?;
    if backup.contains('/') || backup.contains('\\') || backup.contains("..") {
        return Err("Gecersiz yedek adi".to_string());
    }
    let (_c, _n, path) = resolve_uw_path(&canon, &rel)?;
    let dir = backup_dir(&canon);
    let src = dir.join(backup);
    let canon_dir = dir.canonicalize().map_err(|e| format!("{}: {e}", dir.display()))?;
    let canon_src = src.canonicalize().map_err(|e| format!("{}: {e}", src.display()))?;
    if !canon_src.starts_with(&canon_dir) {
        return Err("Yedek klasoru disina cikilamaz".to_string());
    }
    let bytes = std::fs::read(&canon_src).map_err(|e| format!("{}: {e}", canon_src.display()))?;
    let content = String::from_utf8(bytes.clone()).map_err(|e| format!("Yedek UTF-8 degil: {e}"))?;
    parse_file(&rel, &content)?;
    let current = if path.is_file() { std::fs::read(&path).unwrap_or_default() } else { Vec::new() };
    let restore_backup = if path.is_file() {
        Some(write_backup(&canon, &rel, &current, "restore")?)
    } else {
        None
    };
    atomic_write(&path, &bytes)?;
    Ok(json!({
        "file": rel,
        "path": path.to_string_lossy(),
        "restoredFrom": backup,
        "backup": restore_backup,
        "sha256": story_sha256_hex(&bytes),
    }))
}

// ---------------------------------------------------------------------------
// Tauri commands
// ---------------------------------------------------------------------------

#[tauri::command]
pub(crate) async fn story_project_index(root: String) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || story_project_index_inner(&root))
        .await
        .map_err(|e| format!("Hikaye dizini okunamadi: {e}"))?
}

#[tauri::command]
pub(crate) async fn story_native_dialogs(
    root: Option<String>,
    state: Option<String>,
) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let p = root.filter(|s| !s.trim().is_empty()).map(PathBuf::from);
        story_native_dialogs_inner(p.as_deref(), state.as_deref())
    })
    .await
    .map_err(|e| format!("Native diyalog katalogu okunamadi: {e}"))?
}

#[tauri::command]
pub(crate) async fn story_native_menus(root: Option<String>) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let p = root.filter(|s| !s.trim().is_empty()).map(PathBuf::from);
        story_native_menus_inner(p.as_deref())
    })
    .await
    .map_err(|e| format!("Native menu bilgisi okunamadi: {e}"))?
}

#[tauri::command]
pub(crate) async fn story_apply(
    root: String,
    edits: Vec<Value>,
    expected: Option<Value>,
) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || story_apply_inner(&root, &edits, expected.as_ref()))
        .await
        .map_err(|e| format!("Hikaye kaydetme gorevi basarisiz: {e}"))?
}

#[tauri::command]
pub(crate) async fn story_backups(root: String, file: Option<String>) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || story_backups_inner(&root, file.as_deref()))
        .await
        .map_err(|e| format!("Yedek listesi okunamadi: {e}"))?
}

#[tauri::command]
pub(crate) async fn story_restore_backup(
    root: String,
    file: String,
    backup: String,
) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || story_restore_backup_inner(&root, &file, &backup))
        .await
        .map_err(|e| format!("Yedekten geri alma basarisiz: {e}"))?
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_project(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "uw_story_{tag}_{}_{}",
            std::process::id(),
            now_millis()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("features")).unwrap();
        std::fs::write(dir.join("main.uw"), "import features.story\n").unwrap();
        std::fs::write(
            dir.join("features").join("story.uw"),
            "var visits = 0\n\n// existing line\nmenu camp_test {\n    text = \"Camp\"\n    option leave \"Leave\" {\n        screen.return()\n    }\n}\n\ntalk start -> close_window \"Hello\" when visits == 0 {\n    visits += 1\n}\n\nreply start -> close_window \"Bye\"\n",
        )
        .unwrap();
        dir
    }

    fn apply(dir: &Path, edit: Value, with_expected: bool) -> Result<Value, String> {
        let canon = dir.canonicalize().unwrap();
        let idx = build_project_index(&canon)?;
        let rel = edit
            .get("file")
            .and_then(Value::as_str)
            .or_else(|| edit.get("origin").and_then(|o| o.get("file")).and_then(Value::as_str))
            .unwrap_or("features/story.uw");
        let expected = if with_expected {
            let sha = idx["files"][rel]["sha256"].as_str().unwrap_or("").to_string();
            Some(json!([{ "file": rel, "sha256": sha }]))
        } else {
            None
        };
        story_apply_inner(&dir.to_string_lossy(), &[edit], expected.as_ref())
    }

    #[test]
    fn index_extracts_story_declarations() {
        let dir = temp_project("index");
        let idx = build_project_index(&dir).unwrap();
        assert_eq!(idx["format"], "uw-story-index/1");
        assert_eq!(idx["dialogs"].as_array().unwrap().len(), 2);
        assert_eq!(idx["dialogs"][0]["state"], "start");
        assert_eq!(idx["dialogs"][0]["player"], false);
        assert_eq!(idx["dialogs"][1]["player"], true);
        assert_eq!(idx["menus"][0]["name"], "camp_test");
        assert_eq!(idx["menus"][0]["flags"].as_array().unwrap().len(), 0);
        assert_eq!(idx["menus"][0]["options"][0]["id"], "leave");
        assert!(idx["files"]["features/story.uw"]["sha256"].as_str().unwrap().len() == 64);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dialog_add_edit_delete_roundtrip_with_backups() {
        let dir = temp_project("dialog");
        // add
        let res = apply(
            &dir,
            json!({
                "kind": "dialog.add_line", "file": "features/story.uw",
                "from": "start", "to": "lord_pretalk", "player": true,
                "text": "Yeni secenek \"tirnak\"", "when": "visits == 0", "body": "visits += 1"
            }),
            true,
        )
        .unwrap();
        assert!(res["backup"]["backup"].as_str().unwrap().ends_with(".bak"));
        let idx = build_project_index(&dir).unwrap();
        let added = idx["dialogs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|d| d["to"] == "lord_pretalk")
            .unwrap();
        assert_eq!(added["player"], true);
        assert_eq!(added["text"], "Yeni secenek \"tirnak\"");
        let line = added["line"].as_u64().unwrap();
        // edit
        apply(
            &dir,
            json!({
                "kind": "dialog.edit_line",
                "origin": { "file": "features/story.uw", "line": line },
                "expected": { "from": "start", "to": "lord_pretalk", "player": true },
                "text": "Degisti", "when": null
            }),
            true,
        )
        .unwrap();
        let content = std::fs::read_to_string(dir.join("features/story.uw")).unwrap();
        assert!(content.contains("reply start -> lord_pretalk \"Degisti\""));
        assert!(!content.contains("visits == 0\n    visits += 1"));
        // stale expected hash is refused and leaves the file untouched
        let before = std::fs::read(&dir.join("features/story.uw")).unwrap();
        let err = story_apply_inner(
            &dir.to_string_lossy(),
            &[json!({
                "kind": "dialog.delete_line",
                "origin": { "file": "features/story.uw", "line": line },
                "expected": { "from": "start", "to": "lord_pretalk", "player": true }
            })],
            Some(&json!([{ "file": "features/story.uw", "sha256": "deadbeef" }])),
        )
        .unwrap_err();
        assert!(err.contains("degismis"));
        assert_eq!(before, std::fs::read(&dir.join("features/story.uw")).unwrap());
        // delete
        apply(
            &dir,
            json!({
                "kind": "dialog.delete_line",
                "origin": { "file": "features/story.uw", "line": line },
                "expected": { "from": "start", "to": "lord_pretalk", "player": true }
            }),
            true,
        )
        .unwrap();
        let idx2 = build_project_index(&dir).unwrap();
        assert!(idx2["dialogs"].as_array().unwrap().iter().all(|d| d["to"] != "lord_pretalk"));
        let manifest = story_backups_inner(&dir.to_string_lossy(), Some("features/story.uw")).unwrap();
        assert_eq!(manifest["entries"].as_array().unwrap().len(), 3);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn stale_line_identity_is_refused() {
        let dir = temp_project("stale");
        let err = apply(
            &dir,
            json!({
                "kind": "dialog.delete_line",
                "origin": { "file": "features/story.uw", "line": 15 },
                "expected": { "from": "other", "to": "close_window", "player": true }
            }),
            true,
        )
        .unwrap_err();
        assert!(err.contains("beklenen"), "{err}");
        // A line that is not a talk/reply is refused too.
        let err2 = apply(
            &dir,
            json!({
                "kind": "dialog.delete_line",
                "origin": { "file": "features/story.uw", "line": 14 },
                "expected": { "from": "start", "to": "close_window", "player": true }
            }),
            true,
        )
        .unwrap_err();
        assert!(err2.contains("bulunamadi") || err2.contains("degil"), "{err2}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn menu_create_edit_flags_background_and_options() {
        let dir = temp_project("menu");
        apply(
            &dir,
            json!({
                "kind": "menu.create", "file": "features/story.uw",
                "name": "town_story", "text": "Kasaba",
                "flags": ["mnf.scale_picture", "mnf.enable_hot_keys"], "textColor": "#000000",
                "backgroundMesh": "pic_camp",
                "options": [{ "id": "hello", "text": "Merhaba", "when": "visits == 0", "body": "visits += 1" }]
            }),
            true,
        )
        .unwrap();
        let idx = build_project_index(&dir).unwrap();
        let m = idx["menus"].as_array().unwrap().iter().find(|m| m["name"] == "town_story").unwrap();
        assert_eq!(m["flags"], json!(["mnf.scale_picture", "mnf.enable_hot_keys"]));
        assert_eq!(m["text_color"], "#000000");
        assert_eq!(m["background_mesh"], "pic_camp");
        assert_eq!(m["options"].as_array().unwrap().len(), 1);
        let line = m["line"].as_u64().unwrap();
        // edit text + flags + background through project target
        apply(
            &dir,
            json!({
                "kind": "menu.edit_text",
                "target": { "scope": "project", "origin": { "file": "features/story.uw", "line": line } },
                "text": "Yeni kasaba"
            }),
            true,
        )
        .unwrap();
        apply(
            &dir,
            json!({
                "kind": "menu.edit_flags",
                "target": { "scope": "project", "origin": { "file": "features/story.uw", "line": line } },
                "flags": ["mnf.auto_enter"], "textColor": null
            }),
            true,
        )
        .unwrap();
        apply(
            &dir,
            json!({
                "kind": "menu.set_background",
                "target": { "scope": "project", "origin": { "file": "features/story.uw", "line": line } },
                "mesh": "pic_cattle"
            }),
            true,
        )
        .unwrap();
        let idx = build_project_index(&dir).unwrap();
        let m = idx["menus"].as_array().unwrap().iter().find(|m| m["name"] == "town_story").unwrap();
        assert_eq!(m["text"], "Yeni kasaba");
        assert_eq!(m["flags"], json!(["mnf.auto_enter"]));
        assert_eq!(m["text_color"], Value::Null);
        assert_eq!(m["background_mesh"], "pic_cattle");
        // Removing every flag removes the `flags` field; removing the background removes `on enter`.
        apply(
            &dir,
            json!({
                "kind": "menu.edit_flags",
                "target": { "scope": "project", "origin": { "file": "features/story.uw", "line": line } },
                "flags": [], "textColor": null
            }),
            true,
        )
        .unwrap();
        apply(
            &dir,
            json!({
                "kind": "menu.set_background",
                "target": { "scope": "project", "origin": { "file": "features/story.uw", "line": line } },
                "mesh": null
            }),
            true,
        )
        .unwrap();
        let idx_clean = build_project_index(&dir).unwrap();
        let m_clean = idx_clean["menus"].as_array().unwrap().iter().find(|m| m["name"] == "town_story").unwrap();
        assert_eq!(m_clean["flags"].as_array().unwrap().len(), 0);
        assert!(m_clean["flags_raw"].is_null());
        assert!(m_clean["background_mesh"].is_null());
        let opt_line = m_clean["options"][0]["line"].as_u64().unwrap();
        apply(
            &dir,
            json!({
                "kind": "menu.edit_option",
                "origin": { "file": "features/story.uw", "line": opt_line },
                "expected": { "menu": "town_story", "optionId": "hello" },
                "text": "Selam", "when": null, "body": "visits += 2"
            }),
            true,
        )
        .unwrap();
        let idx = build_project_index(&dir).unwrap();
        let m = idx["menus"].as_array().unwrap().iter().find(|m| m["name"] == "town_story").unwrap();
        assert_eq!(m["options"][0]["text"], "Selam");
        assert_eq!(m["options"][0]["when"], Value::Null);
        apply(
            &dir,
            json!({
                "kind": "menu.add_option",
                "target": { "scope": "project", "origin": { "file": "features/story.uw", "line": line } },
                "optionId": "second", "text": "Ikinci",
                "place": { "kind": "after", "anchor": "hello" }
            }),
            true,
        )
        .unwrap();
        let idx = build_project_index(&dir).unwrap();
        let m = idx["menus"].as_array().unwrap().iter().find(|m| m["name"] == "town_story").unwrap();
        let ids: Vec<&str> = m["options"].as_array().unwrap().iter().map(|o| o["id"].as_str().unwrap()).collect();
        assert_eq!(ids, vec!["hello", "second"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn native_overrides_are_single_and_disable_writes_when_false() {
        let dir = temp_project("override");
        apply(
            &dir,
            json!({
                "kind": "dialog.override_native", "file": "features/story.uw",
                "state": "start", "index": 1, "mode": "edit",
                "text": "What now?"
            }),
            true,
        )
        .unwrap();
        let idx = build_project_index(&dir).unwrap();
        assert_eq!(idx["overrideDialogs"][0]["target"], "dialog.start[1]");
        assert_eq!(idx["overrideDialogs"][0]["text"], "What now?");
        let line = idx["overrideDialogs"][0]["line"].as_u64().unwrap();
        // A second declaration in another file is refused by the duplicate scan.
        let err = apply(
            &dir,
            json!({
                "kind": "dialog.override_native", "file": "main.uw",
                "state": "start", "index": 1, "mode": "disable"
            }),
            true,
        )
        .unwrap_err();
        assert!(err.contains("zaten tanimli"));
        // Update in place to disable.
        apply(
            &dir,
            json!({
                "kind": "dialog.override_native", "file": "features/story.uw",
                "state": "start", "index": 1, "mode": "disable"
            }),
            true,
        )
        .unwrap();
        let idx = build_project_index(&dir).unwrap();
        let o = &idx["overrideDialogs"][0];
        assert_eq!(o["line"], line);
        assert_eq!(o["disable"], true);
        assert_eq!(o["text"], Value::Null);
        // Wrap keeps native()
        apply(
            &dir,
            json!({
                "kind": "dialog.override_native", "file": "features/story.uw",
                "state": "start", "index": 1, "mode": "wrap", "body": "visits += 1"
            }),
            true,
        )
        .unwrap();
        let content = std::fs::read_to_string(dir.join("features/story.uw")).unwrap();
        assert!(content.contains("native()\n  visits += 1") || content.contains("native()\nvisits += 1"));
        // Native option override + project new option extension.
        apply(
            &dir,
            json!({
                "kind": "menu.override_native_option", "file": "features/story.uw",
                "menu": "camp", "optionId": "camp_wait_here", "mode": "disable"
            }),
            true,
        )
        .unwrap();
        apply(
            &dir,
            json!({
                "kind": "menu.add_option",
                "target": { "scope": "native", "menu": "start_phase_2" },
                "file": "features/story.uw",
                "optionId": "my_opt", "text": "Ozel", "when": "visits == 0", "body": "visits = 1",
                "place": { "kind": "after", "anchor": "town_1" }
            }),
            true,
        )
        .unwrap();
        let idx = build_project_index(&dir).unwrap();
        assert_eq!(idx["overrideMenuOptions"][0]["target"], "menu.camp.camp_wait_here");
        assert!(idx["extends"].as_array().unwrap().iter().any(|e| e["menu"] == "start_phase_2" && e["id"] == "my_opt" && e["syntax"] == "new"));
        // Native menu background appends `on menu.<m>.enter`.
        apply(
            &dir,
            json!({
                "kind": "menu.set_background",
                "target": { "scope": "native", "menu": "camp" },
                "file": "features/story.uw", "mesh": "pic_camp"
            }),
            true,
        )
        .unwrap();
        let idx = build_project_index(&dir).unwrap();
        assert_eq!(idx["menuEnterHooks"][0]["menu"], "camp");
        assert!(idx["menuEnterHooks"][0]["body"].as_str().unwrap().contains("mesh.pic_camp"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dialog_move_line_swaps_adjacent_same_state_lines() {
        let dir = temp_project("move");
        let r1 = apply(
            &dir,
            json!({ "kind": "dialog.add_line", "file": "features/story.uw", "from": "start", "to": "close_window", "player": false, "text": "A" }),
            true,
        )
        .unwrap();
        assert!(r1["sha256"].as_str().unwrap().len() == 64);
        apply(
            &dir,
            json!({ "kind": "dialog.add_line", "file": "features/story.uw", "from": "start", "to": "close_window", "player": false, "text": "B" }),
            true,
        )
        .unwrap();
        let idx = build_project_index(&dir).unwrap();
        let b_line = idx["dialogs"].as_array().unwrap().iter().find(|d| d["text"] == "B").unwrap()["line"].as_u64().unwrap();
        apply(
            &dir,
            json!({
                "kind": "dialog.move_line",
                "origin": { "file": "features/story.uw", "line": b_line },
                "expected": { "from": "start", "to": "close_window", "player": false },
                "direction": "up"
            }),
            true,
        )
        .unwrap();
        let idx2 = build_project_index(&dir).unwrap();
        let texts: Vec<&str> = idx2["dialogs"].as_array().unwrap().iter().map(|d| d["text"].as_str().unwrap()).collect();
        assert_eq!(texts, vec!["Hello", "Bye", "B", "A"]);
        // Moving the first line up is refused (no line above it in this state/file).
        let hello_line = idx2["dialogs"][0]["line"].as_u64().unwrap();
        let err = apply(
            &dir,
            json!({
                "kind": "dialog.move_line",
                "origin": { "file": "features/story.uw", "line": hello_line },
                "expected": { "from": "start", "to": "close_window", "player": false },
                "direction": "up"
            }),
            true,
        )
        .unwrap_err();
        assert!(err.contains("yok"), "{err}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn override_remove_restores_native_and_menu_override_remove() {
        let dir = temp_project("remove");
        apply(
            &dir,
            json!({ "kind": "dialog.override_native", "file": "features/story.uw", "state": "start", "index": 0, "mode": "disable" }),
            true,
        )
        .unwrap();
        assert_eq!(build_project_index(&dir).unwrap()["overrideDialogs"].as_array().unwrap().len(), 1);
        apply(
            &dir,
            json!({ "kind": "dialog.override_native", "file": "features/story.uw", "state": "start", "index": 0, "mode": "remove" }),
            true,
        )
        .unwrap();
        assert_eq!(build_project_index(&dir).unwrap()["overrideDialogs"].as_array().unwrap().len(), 0);
        // Missing declaration on remove is an error, not a silent no-op.
        let err = apply(
            &dir,
            json!({ "kind": "menu.override_native_option", "file": "features/story.uw", "menu": "camp", "optionId": "camp_action", "mode": "remove" }),
            true,
        )
        .unwrap_err();
        assert!(err.contains("bulunamadi"), "{err}");
        // Native menu title override + remove.
        apply(
            &dir,
            json!({ "kind": "menu.edit_text", "file": "features/story.uw", "target": { "scope": "native", "menu": "camp" }, "text": "Kamp yeri" }),
            true,
        )
        .unwrap();
        assert_eq!(build_project_index(&dir).unwrap()["overrideMenus"][0]["text"], "Kamp yeri");
        apply(
            &dir,
            json!({ "kind": "menu.remove_override", "file": "features/story.uw", "target": { "scope": "native", "menu": "camp" } }),
            true,
        )
        .unwrap();
        assert_eq!(build_project_index(&dir).unwrap()["overrideMenus"].as_array().unwrap().len(), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn indexes_example_menu_demo_read_only() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/menu_demo");
        if !root.is_dir() {
            return;
        }
        let idx = build_project_index(&root).unwrap();
        // override menu.start_phase_2 "…", two option overrides and one `new menu…` option.
        assert_eq!(idx["overrideMenus"].as_array().unwrap().len(), 1);
        assert_eq!(idx["overrideMenus"][0]["menu"], "start_phase_2");
        assert_eq!(idx["overrideMenuOptions"].as_array().unwrap().len(), 2);
        let disabled = idx["overrideMenuOptions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|o| o["optionId"] == "town_6")
            .unwrap();
        assert_eq!(disabled["disable"], true);
        let added = idx["extends"].as_array().unwrap().iter().find(|e| e["id"] == "uw_rich").unwrap();
        assert_eq!(added["syntax"], "new");
        assert_eq!(added["menu"], "start_phase_2");
        assert_eq!(added["place"]["kind"], "after");
        assert_eq!(added["place"]["anchor"], "town_1");
    }

    #[test]
    fn native_catalog_and_menu_metadata_from_atlas() {
        // Atlas staging is optional in a bare checkout; when present verify the catalog shape.
        let Ok(list) = story_native_dialogs_inner(None, None) else {
            return;
        };
        assert!(list["state_count"].as_u64().unwrap() > 100);
        let start = story_native_dialogs_inner(None, Some("start")).unwrap();
        assert!(start["is_initial"].as_bool().unwrap());
        assert!(start["lines"].as_array().unwrap().len() > 10);
        let first = &start["lines"][0];
        assert_eq!(first["key"], "dialog.start[0]");
        assert!(first["source"].as_str().unwrap().starts_with("module_dialogs.py:"));
        // Unknown state is a clear error.
        assert!(story_native_dialogs_inner(None, Some("no_such_state_xyz")).is_err());
        let menus = story_native_menus_inner(None).unwrap();
        let camp = &menus["menus"]["camp"];
        assert!(camp["mesh_name"].is_string());
        assert!(camp["source"].as_str().unwrap().starts_with("module_game_menus.py:"));
    }

    #[test]
    fn rejects_outside_kit_and_records_paths() {
        let dir = temp_project("paths");
        for bad in ["../evil.uw", "C:/evil.uw", "records/x.uw", ".hidden/x.uw", "main.txt"] {
            let err = apply(
                &dir,
                json!({ "kind": "dialog.add_line", "file": bad, "from": "start", "to": "close_window", "player": false, "text": "x" }),
                false,
            )
            .unwrap_err();
            assert!(!err.is_empty(), "{bad}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn backup_rotation_keeps_last_twenty_per_file() {
        let dir = temp_project("rotation");
        let old = std::fs::read(dir.join("features/story.uw")).unwrap();
        let canon = dir.canonicalize().unwrap();
        let mut last = Value::Null;
        let mut created: Vec<String> = Vec::new();
        for i in 0..23 {
            last = write_backup(&canon, "features/story.uw", &old, &format!("test{i}")).unwrap();
            created.push(last["backup"].as_str().unwrap().to_string());
        }
        let manifest = story_backups_inner(&dir.to_string_lossy(), Some("features/story.uw")).unwrap();
        let entries = manifest["entries"].as_array().unwrap();
        assert_eq!(entries.len(), 20);
        assert_eq!(entries.last().unwrap()["backup"], last["backup"]);
        let dir_path = dir.join(BACKUP_ROOT).join(BACKUP_TOOL);
        // The three oldest backups were rotated out; the newest 20 remain on disk.
        for b in &created[..3] {
            assert!(!dir_path.join(b).exists(), "rotated out: {b}");
        }
        for b in &created[3..] {
            assert!(dir_path.join(b).exists(), "kept: {b}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn backup_restore_brings_old_content_back() {
        let dir = temp_project("restore");
        let orig = std::fs::read_to_string(dir.join("features/story.uw")).unwrap();
        let res = apply(
            &dir,
            json!({
                "kind": "dialog.add_line", "file": "features/story.uw",
                "from": "start", "to": "close_window", "player": false, "text": "Extra"
            }),
            true,
        )
        .unwrap();
        let backup = res["backup"]["backup"].as_str().unwrap().to_string();
        let restored = story_restore_backup_inner(&dir.to_string_lossy(), "features/story.uw", &backup).unwrap();
        assert_eq!(restored["restoredFrom"], backup);
        assert_eq!(std::fs::read_to_string(dir.join("features/story.uw")).unwrap(), orig);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

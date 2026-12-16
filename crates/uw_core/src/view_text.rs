//! F8 text/position block view (ROADMAP F8, lane SAL-B06): Native `str_store_*` and `position_*`
//! operations written back as lines of the language, with the text escaping that makes a Native
//! text writable at all (`{`/`"` in a text were the E1/06 a "cannot write" case).
//!
//! ```text
//! (str_store_string, s10, "@You were born…")        → `text.store_string("You were born…")` (the destination register is the value channel, never written)
//! (str_store_string, s5, "@Say \"hi\" {now")          → `text.store_string("Say \"hi\" \{now")`
//! (str_store_string, s10, "@{reg3?daughter:son} …")   → None (an engine hole; see below)
//! (position_set_x, pos53, 1500)                       → `pos53.x = 1.5` (K1: the value is a `*_fixed_point` milli parameter, written in thousandths)
//! (position_get_x, ":dx", ":p")                       → `let dx = p.x`
//! (position_move_y, ":p", 0, 250)                     → `p.move_y(0, 250)`
//! ```
//!
//! **Escaping, from the evidence.** Three writers define what a text may contain, and the view
//! must satisfy all three at once:
//! - The compiled Native `.txt` (`strings.txt`/`quick_strings.txt` in a kit build) stores text
//!   raw on one line; a display newline is the `^` character (`"@Game Rules:^"`,
//!   `module_presentations.py`), and engine substitutions are `{…}` holes (`{reg3}`,
//!   `{s5}`, `{reg3?daughter:son}`, `{!}`, `{king/queen}`, `{playername}` — all in the kit's
//!   own `module_*.py`).
//! - The UW parser (`parse.rs` text splitting) decodes exactly `\n \t \" \\ \{ \}`; any other
//!   escape is an error, a bare `{` opens an interpolated expression, and the lexer skips
//!   `\` + next char inside a string, so `\{` never opens a hole.
//! - The lowering joins literal parts back into one `@…` text, so a literal `{` that the UW
//!   source wrote as `\{` reaches the engine text as a plain `{` — the same character the
//!   Native text carried. The round trip is op-level ([`escape_text`] then parse then lower
//!   gives the same `Arg::Text`), which is the F11 definition.
//!
//! So: `"` → `\"`, `\` → `\\`, newline → `\n`, tab → `\t`, a `{` with no later `}` and a lone
//! `}` → `\{`/`\}`, and `^` stays raw (it is the engine's own newline marker in the Native
//! text; rewriting it would change the text, and a real newline char is written `\n`).
//! `None` (the caller keeps the kit's own form) is returned honestly for: any `{` that a `}`
//! later closes — engine hole or not, the view cannot tell the two apart from the kit's texts
//! alone, and a UW `{expr}` hole re-lowers to a renumbered register, which would break the
//! op-equality round trip — and for control characters the UW language has no escape for
//! (`\r` and the rest of C0/DEL; compare the Python writer in `uw_emit`, which can write
//! `\r`/`\xNN` because Python, not UW, reads it back).
//!
//! **Positions** follow the kit's easy vocabulary (`kit-meta/easy/ops.json`, verified per
//! operation: `pos.x` get/set, `pos.scale_x`, `pos.rotation_around_z`,
//! `pos.distance_to_ground_level`, `pos.normalize_origin`, `pos.move_x`, `pos.rotate_z`,
//! `pos.copy_origin`, `pos.transform_position_to_parent`, `pos.has_line_of_sight_to_position`,
//! `pos.is_behind_position`). A position held in a kit register (`pos53`) renders under its kit
//! name when the caller's renderer has no name for it — ROADMAP F: register names are kit
//! words in the view ("Native context"), the U8 ban covers only written UW code. A get writes
//! a `let` only into a local; into a register/global it stays raw (register naming is F4's).
//! `set_position_delta` and the `pos.*` actions the existing `Viewer::line` already writes are
//! not repeated here.
//!
//! Integrator wiring: `pub mod view_text;` in `lib.rs` next to `pub mod view;`; in
//! `Viewer::line` try [`TextPosView::line`] before the raw fallback, in `Viewer::condition`
//! try [`TextPosView::condition`], and in `Viewer::arg`'s `Arg::Text` arm replace the
//! contains-`"`/`{` refusal with [`TextPosView::text_arg`]. The `render` closure everywhere is
//! the viewer's `arg` (object/value text); this file consults no atlas, so it can never invent
//! a name the atlas does not carry — every other word comes from the caller's renderer.

use crate::{Arg, Op};

/// The F8 text/position view: stateless, built once and lent out like the sibling views.
#[derive(Debug, Default)]
pub struct TextPosView;

/// Escape one Native text (an `Arg::Text` payload: `"@…"` as the raw reader gives it, or `@…`
/// as the lowering gives it) into a UW string body — no surrounding quotes, no leading `@`.
/// `None` when the text carries an engine hole or a character UW cannot write (module docs).
pub fn escape_text(native: &str) -> Option<String> {
    let body = native
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .unwrap_or(native);
    let body = body.strip_prefix('@').unwrap_or(body);
    let mut out = String::with_capacity(body.len());
    let mut chars = body.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            // A `{` a `}` later closes is an engine substitution (or indistinguishable from
            // one); a UW `{expr}` would re-lower renumbered, so the whole text stays raw.
            '{' => {
                if chars.clone().any(|rest| rest == '}') {
                    return None;
                }
                out.push_str("\\{");
            }
            '}' => out.push_str("\\}"),
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 || c as u32 == 0x7f => return None,
            c => out.push(c),
        }
    }
    Some(out)
}

/// The inverse of [`escape_text`]: a UW string body back to the Native text it denotes
/// (without the `@` quick-string marker). Mirrors the parser's escape set exactly — an
/// unknown escape, a trailing `\`, or a bare `{` (a UW interpolation, not a literal) is `None`.
pub fn unescape_text(body: &str) -> Option<String> {
    let mut out = String::with_capacity(body.len());
    let mut chars = body.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => out.push(match chars.next()? {
                'n' => '\n',
                't' => '\t',
                '"' => '"',
                '\\' => '\\',
                '{' => '{',
                '}' => '}',
                _ => return None,
            }),
            '{' => return None,
            c => out.push(c),
        }
    }
    Some(out)
}

/// A Native text as a whole UW string literal (`"…"`), or `None` when it cannot be written.
pub fn quoted_text(native: &str) -> Option<String> {
    Some(format!("\"{}\"", escape_text(native)?))
}

/// `s37`/`pos53`: a kit register name, all digits after the prefix (the empty tail is no name).
fn reg_named(name: &str, prefix: &str) -> bool {
    name.strip_prefix(prefix)
        .is_some_and(|tail| !tail.is_empty() && tail.bytes().all(|b| b.is_ascii_digit()))
}

/// An identifier the language can bind/write after `let` (a bare local's name, `:` stripped).
fn ident(name: &str) -> Option<&str> {
    let name = name.strip_prefix(':').unwrap_or(name);
    let mut chars = name.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
        _ => return None,
    }
    name.chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_')
        .then_some(name)
}

/// The component word of a `position_get_<c>`/`position_set_<c>` pair (`x`, `scale_y`, …) each
/// direction writes, or `None` for any other operation.
fn component(op_name: &str, get: bool) -> Option<&'static str> {
    let (get_name, _set_name, word) = match op_name {
        "position_get_x" | "position_set_x" => ("position_get_x", "position_set_x", "x"),
        "position_get_y" | "position_set_y" => ("position_get_y", "position_set_y", "y"),
        "position_get_z" | "position_set_z" => ("position_get_z", "position_set_z", "z"),
        "position_get_scale_x" | "position_set_scale_x" => {
            ("position_get_scale_x", "position_set_scale_x", "scale_x")
        }
        "position_get_scale_y" | "position_set_scale_y" => {
            ("position_get_scale_y", "position_set_scale_y", "scale_y")
        }
        "position_get_scale_z" | "position_set_scale_z" => {
            ("position_get_scale_z", "position_set_scale_z", "scale_z")
        }
        _ => return None,
    };
    if op_name == get_name {
        get.then_some(word)
    } else {
        (!get).then_some(word)
    }
}

/// Get-only position readers `(destination, position)` and the word each reads as
/// (`ops.json`: `pos.rotation_around_z`, `pos.distance_to_ground_level`, …).
const READERS: &[(&str, &str)] = &[
    ("position_get_rotation_around_x", "rotation_around_x"),
    ("position_get_rotation_around_y", "rotation_around_y"),
    ("position_get_rotation_around_z", "rotation_around_z"),
    ("position_get_distance_to_terrain", "distance_to_terrain"),
    (
        "position_get_distance_to_ground_level",
        "distance_to_ground_level",
    ),
    ("position_normalize_origin", "normalize_origin"),
];

impl TextPosView {
    /// One Native text argument as the language writes it: a quoted, escaped UW literal.
    /// `None` for any other argument and for a text UW cannot write (see [`escape_text`]).
    pub fn text_arg(&self, arg: &Arg) -> Option<String> {
        match arg {
            Arg::Text(text) => quoted_text(text),
            _ => None,
        }
    }

    /// One position operation as a line of the language, or `None` when the shape is not one
    /// this view writes (the caller keeps the kit's own form). `render` writes object and
    /// value arguments (the viewer's `arg`); a place a text value goes is written through
    /// [`TextPosView::text_arg`] instead, so escaping is never bypassed.
    pub fn line(&self, op: &Op, render: &dyn Fn(&Arg) -> Option<String>) -> Option<String> {
        if op.neg || op.this_or_next {
            return None;
        }
        // `str_store_<rest>(<dst>, …)` → `text.store_<rest>(…)`: the whole family. The
        // destination register is NOT written — the language's text words take only their
        // value arguments and deliver the text as a value (the compiler chooses the
        // register). Writing the Native dest (`text.store_troop_name(5, …)`) names no
        // property the language has, so the line would not lower at all.
        if let Some(rest) = op.name.strip_prefix("str_store_") {
            let (_dst, args) = op.args.split_first()?;
            let mut parts = Vec::with_capacity(args.len());
            for arg in args {
                parts.push(self.word(arg, render)?);
            }
            return Some(format!("text.store_{rest}({})", parts.join(", ")));
        }
        if let Some(word) = component(&op.name, false) {
            let [pos, value] = op.args.as_slice() else {
                return None;
            };
            // K1: a component setter's value is a `*_fixed_point` milli parameter, so an
            // integer literal reads in thousandths (`1.5` for the engine's 1500) and relowers
            // to the same engine value; any other value keeps the shared rendering.
            let value_text = match value {
                Arg::Int(n) => crate::ty::record_milli(*n),
                other => self.word(other, render)?,
            };
            return Some(format!(
                "{}.{} = {}",
                self.position(pos, render)?,
                word,
                value_text
            ));
        }
        if let Some(word) = component(&op.name, true)
            .or_else(|| READERS.iter().find(|(n, _)| *n == op.name).map(|(_, w)| *w))
        {
            let [dest, pos] = op.args.as_slice() else {
                return None;
            };
            let Arg::Local(dest) = dest else { return None };
            return Some(format!(
                "let {} = {}.{}",
                ident(dest)?,
                self.position(pos, render)?,
                word
            ));
        }
        match op.name.as_str() {
            "agent_get_position" | "party_get_position" | "prop_instance_get_position" => {
                let [pos, obj] = op.args.as_slice() else {
                    return None;
                };
                let expected = match op.name.as_str() {
                    "agent_get_position" => "agent",
                    "party_get_position" => "party",
                    _ => "prop",
                };
                let obj_text = self.word(obj, render)?;
                if obj_text.chars().next().is_some_and(|c| c.is_ascii_digit())
                    || (obj_text.contains('.') && obj_text.split('.').next() != Some(expected))
                {
                    return None;
                }
                return Some(format!("{} = {obj_text}.position", self.position(pos, render)?));
            }
            "agent_get_look_position" => {
                let [pos, obj] = op.args.as_slice() else {
                    return None;
                };
                let obj_text = self.word(obj, render)?;
                if obj_text.chars().next().is_some_and(|c| c.is_ascii_digit())
                    || (obj_text.contains('.')
                        && !matches!(obj_text.split('.').next(), Some("agent" | "global")))
                {
                    return None;
                }
                return Some(format!(
                    "{} = {obj_text}.look_position",
                    self.position(pos, render)?
                ));
            }
            "entry_point_get_position" => {
                let [pos, entry] = op.args.as_slice() else {
                    return None;
                };
                return Some(format!(
                    "{} = entry_point.position({})",
                    self.position(pos, render)?,
                    self.word(entry, render)?
                ));
            }
            "mission_cam_get_position" => {
                let [pos] = op.args.as_slice() else {
                    return None;
                };
                return Some(format!(
                    "{} = mission.cam_position",
                    self.position(pos, render)?
                ));
            }
            "position_move_x" | "position_move_y" | "position_move_z" => {
                let [pos, movement, value] = op.args.as_slice() else {
                    return None;
                };
                let axis = &op.name["position_move_".len()..];
                Some(format!(
                    "{}.move_{axis}({}, {})",
                    self.position(pos, render)?,
                    self.word(movement, render)?,
                    self.word(value, render)?
                ))
            }
            "position_rotate_x" | "position_rotate_y" | "position_rotate_z" => {
                let (pos, args) = op.args.split_first()?;
                if !(1..=2).contains(&args.len()) {
                    return None;
                }
                let axis = &op.name["position_rotate_".len()..];
                let mut parts = vec![self.position(pos, render)?];
                for arg in args {
                    parts.push(self.word(arg, render)?);
                }
                let target = parts.remove(0);
                Some(format!("{target}.rotate_{axis}({})", parts.join(", ")))
            }
            "position_copy_origin" | "position_copy_rotation" => {
                let [dst, src] = op.args.as_slice() else {
                    return None;
                };
                let word = &op.name["position_".len()..];
                Some(format!(
                    "{}.{}({})",
                    self.position(dst, render)?,
                    word,
                    self.position(src, render)?
                ))
            }
            "position_transform_position_to_parent" | "position_transform_position_to_local" => {
                let [dst, parent, pos] = op.args.as_slice() else {
                    return None;
                };
                let word = &op.name["position_".len()..];
                Some(format!(
                    "{}.{}({}, {})",
                    self.position(dst, render)?,
                    word,
                    self.position(parent, render)?,
                    self.position(pos, render)?
                ))
            }
            _ => None,
        }
    }

    /// A position condition as an expression (`p.has_line_of_sight_to_position(q)`), `not`-ed
    /// when the operation is negated; `None` for any other operation or a `this_or_next` one.
    pub fn condition(&self, op: &Op, render: &dyn Fn(&Arg) -> Option<String>) -> Option<String> {
        if op.this_or_next {
            return None;
        }
        let word = match op.name.as_str() {
            "position_has_line_of_sight_to_position" => "has_line_of_sight_to_position",
            "position_is_behind_position" => "is_behind_position",
            _ => return None,
        };
        let [a, b] = op.args.as_slice() else {
            return None;
        };
        let text = format!(
            "{}.{word}({})",
            self.position(a, render)?,
            self.position(b, render)?
        );
        Some(if op.neg { format!("not {text}") } else { text })
    }

    /// A value argument as written: a text through the escaping path, anything else through
    /// the caller's renderer.
    fn word(&self, arg: &Arg, render: &dyn Fn(&Arg) -> Option<String>) -> Option<String> {
        match arg {
            Arg::Text(_) => self.text_arg(arg),
            Arg::Name(name) if reg_named(name, "s") || reg_named(name, "pos") => {
                render(arg).or_else(|| Some(name.clone()))
            }
            _ => render(arg),
        }
    }

    /// A position argument: the renderer's word, a kit register name (`pos53`), or a raw kit
    /// position register index `0..=63` (`header_common.py`: `pos0 = 0 .. pos63 = 63`).
    fn position(&self, arg: &Arg, render: &dyn Fn(&Arg) -> Option<String>) -> Option<String> {
        match arg {
            Arg::Name(name) if reg_named(name, "pos") => Some(name.clone()),
            Arg::Int(n) if (0..=63).contains(n) => Some(format!("pos{n}")),
            _ => render(arg),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(arg: &Arg) -> Option<String> {
        match arg {
            Arg::Name(other) if other == "trp_player" => Some("troop.player".to_owned()),
            Arg::Name(other) if other == "p_town_6" => Some("party.town_6".to_owned()),
            Arg::Name(other) => Some(other.clone()),
            Arg::Local(name) => Some(name.trim_start_matches(':').to_owned()),
            Arg::Int(n) => Some(n.to_string()),
            Arg::Global(name) => Some(name.clone()),
            Arg::Reg(n) => Some(format!("reg{n}")),
            Arg::Text(_) => None, // texts go through the view's own escaping, never the renderer
            Arg::ScriptIndex(_) => None,
        }
    }

    fn op(name: &str, args: Vec<Arg>) -> Op {
        Op {
            name: name.to_owned(),
            args,
            neg: false,
            this_or_next: false,
        }
    }

    fn name(text: &str) -> Arg {
        Arg::Name(text.to_owned())
    }

    fn text(native: &str) -> Arg {
        Arg::Text(native.to_owned())
    }

    /// The Native payload the way the raw reader gives it: quoted, `@`-marked.
    fn native_text(body: &str) -> String {
        format!("\"@{body}\"")
    }

    #[test]
    fn plain_native_text_escapes_to_a_uw_string_body() {
        // Kit evidence: module_simple_triggers.py / module_presentations.py quick texts.
        for (native, body) in [
            (
                "\"@ Your tactics skill has increased by 1.\"",
                " Your tactics skill has increased by 1.",
            ),
            ("\"@Game Rules:^\"", "Game Rules:^"), // `^` is the engine newline marker: kept raw
            ("\"@0\"", "0"),
            ("@no quotes at all", "no quotes at all"), // the lowering's form, no wrapping quotes
            ("\"@\"", ""),
        ] {
            assert_eq!(escape_text(native).as_deref(), Some(body), "{native}");
            let quoted = format!("\"{body}\"");
            assert_eq!(
                quoted_text(native).as_deref(),
                Some(quoted.as_str()),
                "{native}"
            );
        }
    }

    #[test]
    fn quotes_backslashes_and_control_escapes_round_trip() {
        let cases = [
            "Say \"hi\" to him",
            "a\\b",
            "line one\nline two",
            "tab\there",
            "open { brace", // never closed: not an engine hole, a literal
            "close } brace",
            "^^ literal carets ^^",
            "Çok güzel — Türkçe metin",
        ];
        for body in cases {
            let escaped = escape_text(&native_text(body)).expect("writable");
            assert_eq!(
                unescape_text(&escaped).as_deref(),
                Some(body),
                "{body:?} -> {escaped:?}"
            );
        }
        assert_eq!(
            escape_text(&native_text("Say \"hi\"")).as_deref(),
            Some("Say \\\"hi\\\"")
        );
        assert_eq!(escape_text(&native_text("a\nb")).as_deref(), Some("a\\nb"));
    }

    #[test]
    fn engine_holes_and_unwritable_controls_stay_raw() {
        // Every hole shape the kit's own texts carry; a UW `{expr}` would re-lower renumbered.
        for body in [
            "{reg3}",
            "{s5}",
            "{reg3?daughter:son}",
            "{reg65?my Lady:my Lord}",
            "{!}",
            "{king/queen}",
            "{playername}",
            "before {reg0} after",
            "{anything} closed braces are not told apart from holes",
        ] {
            assert_eq!(escape_text(&native_text(body)), None, "{body}");
            let view = TextPosView;
            assert_eq!(view.text_arg(&text(&native_text(body))), None, "{body}");
        }
        // UW has no `\r` or `\xNN` escape (the parser refuses them), so these cannot be written.
        for body in ["carriage\rreturn", "bell\u{7}here", "del\u{7f}here"] {
            assert_eq!(escape_text(&native_text(body)), None, "{body:?}");
        }
    }

    #[test]
    fn unescape_mirrors_the_parsers_escape_set() {
        assert_eq!(
            unescape_text("a\\nb\\tc\\\"d\\\\e\\{f\\}g").as_deref(),
            Some("a\nb\tc\"d\\e{f}g")
        );
        assert_eq!(
            unescape_text("bare } is a literal").as_deref(),
            Some("bare } is a literal")
        );
        for body in [
            "bad \\r escape",
            "bad \\x41 escape",
            "trailing \\",
            "a {expr} hole",
        ] {
            assert_eq!(unescape_text(body), None, "{body}");
        }
    }

    #[test]
    fn str_store_lines_write_the_text_escaped() {
        let view = TextPosView;
        let store = op(
            "str_store_string",
            vec![
                name("s10"),
                text(&native_text(
                    "You were born the {reg3?daughter:son} of travelling merchants,",
                )),
            ],
        );
        assert_eq!(
            view.line(&store, &render),
            None,
            "a holed text stays in the kit form"
        );
        let store = op(
            "str_store_string",
            vec![
                name("s10"),
                text(&native_text(
                    "You came into the world a declining nobility,",
                )),
            ],
        );
        assert_eq!(
            view.line(&store, &render).as_deref(),
            Some("text.store_string(\"You came into the world a declining nobility,\")")
        );
        let quoted = op(
            "str_store_string",
            vec![name("s5"), text(&native_text("Say \"hi\" now"))],
        );
        assert_eq!(
            view.line(&quoted, &render).as_deref(),
            Some("text.store_string(\"Say \\\"hi\\\" now\")")
        );
        let copy = op("str_store_string_reg", vec![name("s37"), name("s27")]);
        assert_eq!(
            view.line(&copy, &render).as_deref(),
            Some("text.store_string_reg(s27)")
        );
        let troop = op(
            "str_store_troop_name",
            vec![name("s36"), name("trp_player")],
        );
        assert_eq!(
            view.line(&troop, &render).as_deref(),
            Some("text.store_troop_name(troop.player)")
        );
    }

    #[test]
    fn position_components_read_and_write_as_fields() {
        let view = TextPosView;
        let set = op(
            "position_set_x",
            vec![Arg::Local(":p".into()), Arg::Int(1500)],
        );
        assert_eq!(view.line(&set, &render).as_deref(), Some("p.x = 1.5"));
        let set_reg = op("position_set_y", vec![name("pos53"), Arg::Int(-250)]);
        assert_eq!(
            view.line(&set_reg, &render).as_deref(),
            Some("pos53.y = -0.25")
        );
        let get = op(
            "position_get_z",
            vec![Arg::Local(":dz".into()), Arg::Local(":p".into())],
        );
        assert_eq!(view.line(&get, &render).as_deref(), Some("let dz = p.z"));
        let scale = op("position_set_scale_x", vec![name("pos54"), Arg::Int(2000)]);
        assert_eq!(
            view.line(&scale, &render).as_deref(),
            Some("pos54.scale_x = 2")
        );
        let rotation = op(
            "position_get_rotation_around_z",
            vec![Arg::Local(":rz".into()), name("pos55")],
        );
        assert_eq!(
            view.line(&rotation, &render).as_deref(),
            Some("let rz = pos55.rotation_around_z")
        );
        // A get into a register or a global is F4 register naming, not this view's to invent.
        for dest in [Arg::Reg(3), Arg::Global("$g_x".into()), name("pos56")] {
            let get = op("position_get_x", vec![dest, Arg::Local(":p".into())]);
            assert_eq!(view.line(&get, &render), None);
        }
    }

    #[test]
    fn position_actions_read_as_calls_on_the_position() {
        let view = TextPosView;
        let mov = op(
            "position_move_y",
            vec![Arg::Local(":p".into()), Arg::Int(0), Arg::Int(250)],
        );
        assert_eq!(
            view.line(&mov, &render).as_deref(),
            Some("p.move_y(0, 250)")
        );
        let rotate = op(
            "position_rotate_z",
            vec![name("pos53"), Arg::Int(90), Arg::Int(1)],
        );
        assert_eq!(
            view.line(&rotate, &render).as_deref(),
            Some("pos53.rotate_z(90, 1)")
        );
        let copy = op(
            "position_copy_origin",
            vec![name("pos54"), Arg::Local(":p".into())],
        );
        assert_eq!(
            view.line(&copy, &render).as_deref(),
            Some("pos54.copy_origin(p)")
        );
        let transform = op(
            "position_transform_position_to_local",
            vec![name("pos55"), name("pos53"), Arg::Local(":p".into())],
        );
        assert_eq!(
            view.line(&transform, &render).as_deref(),
            Some("pos55.transform_position_to_local(pos53, p)")
        );
    }

    #[test]
    fn position_conditions_read_as_expressions() {
        let view = TextPosView;
        let sight = op(
            "position_has_line_of_sight_to_position",
            vec![Arg::Local(":a".into()), Arg::Local(":b".into())],
        );
        assert_eq!(
            view.condition(&sight, &render).as_deref(),
            Some("a.has_line_of_sight_to_position(b)")
        );
        let mut negated = sight.clone();
        negated.neg = true;
        assert_eq!(
            view.condition(&negated, &render).as_deref(),
            Some("not a.has_line_of_sight_to_position(b)")
        );
        let mut joined = sight;
        joined.this_or_next = true;
        assert_eq!(view.condition(&joined, &render), None);
    }

    #[test]
    fn wrong_shapes_negations_and_unknown_ops_stay_raw() {
        let view = TextPosView;
        for (op_name, args) in [
            ("position_set_x", vec![Arg::Local(":p".into())]),
            ("position_get_x", vec![Arg::Local(":d".into())]),
            (
                "position_move_x",
                vec![Arg::Local(":p".into()), Arg::Int(0)],
            ),
            ("position_rotate_x", vec![Arg::Local(":p".into())]),
            ("position_copy_origin", vec![name("pos53")]),
            (
                "position_get_screen_projection",
                vec![name("pos53"), name("pos54")],
            ),
            (
                "set_position_delta",
                vec![Arg::Int(1), Arg::Int(2), Arg::Int(3)],
            ), // already the viewer's line
            ("str_store_string", vec![]),
            ("player_set_position", vec![Arg::Int(1), name("pos53")]),
        ] {
            assert_eq!(view.line(&op(op_name, args), &render), None, "{op_name}");
        }
        let mut negated = op("position_set_x", vec![Arg::Local(":p".into()), Arg::Int(1)]);
        negated.neg = true;
        assert_eq!(view.line(&negated, &render), None);
        let mut ton = op("position_set_x", vec![Arg::Local(":p".into()), Arg::Int(1)]);
        ton.this_or_next = true;
        assert_eq!(view.line(&ton, &render), None);
        // A value the renderer cannot write keeps the whole line raw.
        let no_globals = |arg: &Arg| match arg {
            Arg::Global(_) => None,
            other => render(other),
        };
        let set = op(
            "position_set_x",
            vec![Arg::Local(":p".into()), Arg::Global("$g_x".into())],
        );
        assert_eq!(view.line(&set, &no_globals), None);
        // A bad local name (`:2x`) is no `let` target.
        let get = op(
            "position_get_x",
            vec![Arg::Local(":2x".into()), Arg::Local(":p".into())],
        );
        assert_eq!(view.line(&get, &render), None);
    }
}

//! `menus.txt` + `conversation.txt` -> operation blocks (kit `process_game_menus.py`,
//! `process_dialogs.py` formats).
//!
//! Formats, verified against the kit writers (do not guess from the samples):
//!
//! - `save_statement_block` ALWAYS writes its count (`" %d "`, even for an empty block), so an
//!   empty block is a single `0` token; a count is never omitted.
//! - `menus.txt`: header `menusfile version 1`, menu count, then per menu
//!   `menu_<id> <flags> <text> <mesh>` + enter block + option count, then per option
//!   `mno_<id>` + condition block + `<text>` + consequence block + `<jump>` (`.` when the
//!   option has no fifth field). Options of one menu are written back to back with no
//!   separator besides the spaces each field write adds, so menus are read as one token
//!   stream, not line by line. `flags` can exceed `i64` (Native's first menu carries a
//!   tagged-looking bitfield), so it is validated as `i128`, never parsed as `i64`.
//! - `conversation.txt`: header `dialogsfile version 2`, line count, then one dialog per
//!   line: `dlga_<in>:<out> <speaker> <input-state #>` + condition block + `<text>` +
//!   `<output-state #>` + consequence block + `<voice-over>`. State names are the parts of
//!   the `dlga_` token around the first `:` (the output part may carry a `.<n>` duplicate
//!   suffix from `create_auto_id2`).
//!
//! Empty fields and the kit's double spaces: every writer write adds its own surrounding
//! spaces, so adjacent fields are routinely separated by TWO spaces — splitting naively on
//! single spaces yields an empty token between them (e.g. before every block count in
//! `conversation.txt`, and before an option's text/consequence/jump in `menus.txt`; one
//! dialog sample reads `... 4095 0  106 ...`, i.e. input state `0`, a separator empty, then
//! a 106-statement condition — not an empty condition). The tokenizer therefore splits on
//! single `' '` and preserves empty fields, and the readers skip those separator empties
//! everywhere EXCEPT at a genuine text position, where an empty token means an empty text
//! (empty menu text/mesh) and must be consumed positionally, or the following fields shift.
//! Two sentinel quirks of the writers are handled explicitly: an empty dialog text is
//! followed by a literal `NO_TEXT` token, and every dialog line ends with a voice-over
//! token (`NO_VOICEOVER` when the source line had none).
//!
//! Text tokens are skipped, never converted: a [`TxtBlock`] carries only operations, and
//! the record layer owns the texts (underscore-encoded in these files). One ambiguity is
//! unavoidable: an option text that is a bare integer is indistinguishable from an empty
//! text followed by the consequence block count, so it is read as empty (kit texts are
//! underscore sentences; no Native option text is a bare integer).
//!
//! Block/id choices, made once here:
//! - Menus emit EVERY block, empty ones included (enter first, then condition/consequence
//!   per option), mirroring `extract::menus`; dialogs emit only non-empty blocks.
//! - `TxtBlock.id` is the record's file token (`menu_<name>` for menus, the full
//!   `dlga_<in>:<out>` token for dialogs). Label segments, however, use the stripped names
//!   (`menus/<name>/<option>/condition`, `dialogs/<state>[<n>]/condition`) to match the
//!   atlas-side labels. `<n>` is the 0-based index of the line among the lines of its
//!   input state, counted whether or not the line produced a block.
//! - `menu_ids` returns the file tokens (`menu_<name>`, atlas entry-id form) in file order,
//!   because `TxtMod` id lists feed tagged-operand resolution for the `menus` table.
//! - Errors name the menu or dialog line (file line number + id where known) and abort;
//!   nothing is silently skipped. The one best-effort exception is `menu_ids`, whose
//!   signature has no `Result`: on a structural failure it falls back to a line scan.

use std::collections::BTreeMap;

use serde_json::Value;

use super::ops::{block_json, read_block};
use super::{ParsedOps, TxtBlock, TxtMod};
use crate::RawOp;

const MENUS_TABLE: &str = "menus";
const DIALOGS_TABLE: &str = "dialogs";

/// One token of the preserved-empty tokenization, with its 1-based file line.
#[derive(Debug, Clone)]
struct Tok {
    text: String,
    line: usize,
}

/// Splits every line on single spaces, preserving empty fields (see module docs).
fn tokenize(text: &str) -> Vec<Tok> {
    let mut out = Vec::new();
    for (i, line) in text.lines().enumerate() {
        for tok in line.split(' ') {
            out.push(Tok {
                text: tok.to_owned(),
                line: i + 1,
            });
        }
    }
    out
}

/// A forward cursor over preserved-empty tokens.
struct Cursor {
    toks: Vec<Tok>,
    pos: usize,
}

impl Cursor {
    fn new(toks: Vec<Tok>) -> Self {
        Self { toks, pos: 0 }
    }

    /// Skips separator empties (writer double-spaces and blank-line artifacts).
    fn skip_empty(&mut self) {
        while self.toks.get(self.pos).is_some_and(|t| t.text.is_empty()) {
            self.pos += 1;
        }
    }

    /// The next non-empty token without consuming anything.
    fn peek_field(&self) -> Option<&Tok> {
        let mut i = self.pos;
        while self.toks.get(i).is_some_and(|t| t.text.is_empty()) {
            i += 1;
        }
        self.toks.get(i)
    }

    /// Takes the very next token, empty or not (genuine empty-field positions only).
    fn next_raw(&mut self, ctx: &str) -> Result<Tok, String> {
        let tok = self
            .toks
            .get(self.pos)
            .ok_or_else(|| format!("{ctx}: unexpected end of file"))?;
        let tok = tok.clone();
        self.pos += 1;
        Ok(tok)
    }

    /// Skips separator empties, then takes the next token.
    fn next_field(&mut self, ctx: &str) -> Result<Tok, String> {
        self.skip_empty();
        self.next_raw(ctx)
    }

    /// Takes one integer token (skipping separator empties) and appends it to `raw`.
    fn next_int(&mut self, ctx: &str, what: &str, raw: &mut Vec<i64>) -> Result<i64, String> {
        let tok = self.next_field(ctx)?;
        let v: i64 = tok.text.parse().map_err(|_| {
            format!(
                "{ctx} line {}: expected an integer ({what}), got `{}`",
                tok.line, tok.text
            )
        })?;
        raw.push(v);
        Ok(v)
    }

    /// Reads one count-prefixed operation block (kit `save_statement_block` shape),
    /// collecting its raw integers first so [`read_block`] does the decoding.
    fn read_ops(&mut self, m: &TxtMod, ctx: &str) -> Result<Vec<RawOp>, String> {
        let mut raw: Vec<i64> = Vec::new();
        let count = self.next_int(ctx, "block count", &mut raw)?;
        if count < 0 {
            return Err(format!("{ctx}: negative operation count {count}"));
        }
        for _ in 0..count {
            self.next_int(ctx, "operation code", &mut raw)?;
            let argc = self.next_int(ctx, "argument count", &mut raw)?;
            if argc < 0 {
                return Err(format!("{ctx}: negative argument count {argc}"));
            }
            for _ in 0..argc {
                self.next_int(ctx, "operand", &mut raw)?;
            }
        }
        let mut pos = 0;
        read_block(&raw, &mut pos, m).map_err(|e| format!("{ctx}: {e}"))
    }
}

/// Parses a count token into a `usize`, naming the context and line on failure.
fn parse_count(tok: &Tok, ctx: &str) -> Result<usize, String> {
    let n: i64 = tok.text.parse().map_err(|_| {
        format!(
            "{ctx} line {}: expected a count, got `{}`",
            tok.line, tok.text
        )
    })?;
    usize::try_from(n).map_err(|_| format!("{ctx} line {}: negative count {n}", tok.line))
}

/// Validates that a header field token is an integer in `i128` range (menu flags and the
/// dialog speaker exceed `i64` in real files; the values themselves are not kept here).
fn check_header_int(tok: &Tok, ctx: &str, what: &str) -> Result<(), String> {
    tok.text.parse::<i128>().map(|_| ()).map_err(|_| {
        format!(
            "{ctx} line {}: expected an integer ({what}), got `{}`",
            tok.line, tok.text
        )
    })
}

/// One dialog state index token resolved to its name: `dialog_states.txt` by index when the
/// folder lists states, otherwise the `dlga_<in>:<out>` token part (`fallback`).
fn dialog_state_name(m: &TxtMod, tok: &Tok, ctx: &str, fallback: &str) -> Result<String, String> {
    let index: i64 = tok.text.parse().map_err(|_| {
        format!("{ctx} line {}: expected a dialog state index, got `{}`", tok.line, tok.text)
    })?;
    // A negative index is corrupt, not "unlisted": falling back to the token name
    // would silently accept it (an out-of-range positive index still falls back).
    if index < 0 {
        return Err(format!(
            "{ctx} line {}: negative dialog state index {index}",
            tok.line
        ));
    }
    Ok(m.dialog_state(index).unwrap_or(fallback).to_owned())
}

/// The output-state part of a `dlga_<in>:<out>` token without a `.<n>` duplicate suffix.
fn output_state_part(output: &str) -> &str {
    match output.rsplit_once('.') {
        Some((head, tail)) if !tail.is_empty() && tail.bytes().all(|b| b.is_ascii_digit()) => head,
        _ => output,
    }
}

fn menu_name(id_token: &str) -> &str {
    id_token.strip_prefix("menu_").unwrap_or(id_token)
}

fn option_name(id_token: &str) -> &str {
    id_token.strip_prefix("mno_").unwrap_or(id_token)
}

/// Menu ids in file order (full `menu_<name>` file tokens).
pub fn menu_ids(text: &str) -> Vec<String> {
    match scan_menus(text, &TxtMod::default(), None) {
        Ok((ids, _)) => ids,
        Err(_) => {
            // Best-effort fallback (no Result in this signature): menu headers start a line.
            text.lines()
                .filter_map(|line| {
                    let first = line.trim_start().split(' ').next()?;
                    first.starts_with("menu_").then(|| first.to_owned())
                })
                .collect()
        }
    }
}

/// Parses every menu (enter block + option condition/consequence blocks).
pub fn parse_menus(text: &str, m: &TxtMod) -> Result<ParsedOps, String> {
    let (_, blocks) = scan_menus(text, m, None)?;
    Ok(ParsedOps {
        table: MENUS_TABLE.to_owned(),
        blocks,
    })
}

/// Menu records as atlas values `[name, flags, text, mesh, enter block, {list: options}]`
/// (`module_game_menus.py`); an option is `[name, condition, text, consequence]` plus the
/// jump (door) text as a fifth element when the file token is not `.`. Underscore-encoded
/// texts have their spaces restored. The id is the `menu_<name>` file token.
pub fn parse_menu_records(text: &str, m: &TxtMod) -> Result<Vec<(String, Value)>, String> {
    let mut records = Vec::new();
    scan_menus(text, m, Some(&mut records))?;
    Ok(records)
}

/// The shared menu walk behind [`menu_ids`] and [`parse_menus`]: ids + blocks, or the
/// first structural error, naming the menu (and its file line) it belongs to.
fn scan_menus(
    text: &str,
    m: &TxtMod,
    mut records: Option<&mut Vec<(String, Value)>>,
) -> Result<(Vec<String>, Vec<TxtBlock>), String> {
    let mut cur = Cursor::new(tokenize(text));
    let header: Vec<String> = (0..3)
        .map(|_| cur.next_field("menus.txt header").map(|t| t.text))
        .collect::<Result<_, _>>()?;
    if header[0] != "menusfile" || header[1] != "version" || header[2] != "1" {
        return Err(format!(
            "menus.txt line 1: expected `menusfile version 1`, got `{}`",
            header.join(" ")
        ));
    }
    let count_tok = cur.next_field("menus.txt menu count")?;
    let count = parse_count(&count_tok, "menus.txt menu count")?;

    let mut ids = Vec::with_capacity(count.min(4096));
    let mut blocks = Vec::new();
    for menu_idx in 0..count {
        let id_tok = cur.next_field(&format!("menus.txt menu #{menu_idx}"))?;
        if id_tok.text.starts_with("mno_") || id_tok.text.parse::<i64>().is_ok() {
            return Err(format!(
                "menus.txt line {}: expected a menu id for menu #{menu_idx}, got `{}`",
                id_tok.line, id_tok.text
            ));
        }
        let id = id_tok.text.clone();
        let ctx = format!("menus.txt line {} ({id})", id_tok.line);
        ids.push(id.clone());
        let name = menu_name(&id).to_owned();

        let flags = cur.next_field(&format!("{ctx} flags"))?;
        check_header_int(&flags, &ctx, "menu flags")?;
        // The flags bitfield can exceed i64 (see module docs); the atlas holds it as one
        // unsigned integer, so a value outside u64 is an error, never a wrap.
        let flags_value: u64 = flags.text.parse().map_err(|_| {
            format!(
                "{ctx} line {}: menu flags `{}` do not fit an unsigned 64-bit integer",
                flags.line, flags.text
            )
        })?;
        // Text and mesh are positional: an empty token here is a real empty field.
        let menu_text = cur.next_raw(&format!("{ctx} text"))?.text.replace('_', " ");
        let menu_mesh = cur.next_raw(&format!("{ctx} mesh"))?.text;

        let enter = cur.read_ops(m, &format!("{ctx} enter block"))?;
        let enter_ops = enter.clone();
        blocks.push(TxtBlock {
            table: MENUS_TABLE.to_owned(),
            id: id.clone(),
            label: format!("{MENUS_TABLE}/{name}/enter"),
            ops: enter,
        });

        let opt_count_tok = cur.next_field(&format!("{ctx} option count"))?;
        let opt_count = parse_count(&opt_count_tok, &ctx)?;
        let mut option_values: Vec<Value> = Vec::with_capacity(opt_count.min(8192));
        for opt_idx in 0..opt_count {
            let octx = format!("{ctx} option #{opt_idx}");
            let opt_tok = cur.next_field(&octx)?;
            if opt_tok.text.starts_with("menu_") || opt_tok.text.parse::<i64>().is_ok() {
                let bad = if opt_tok.text.starts_with("menu_") {
                    "the next menu started early (option count too large?)"
                } else {
                    "expected an option id"
                };
                return Err(format!(
                    "{octx} line {}: {bad}, got `{}`",
                    opt_tok.line, opt_tok.text
                ));
            }
            let opt = option_name(&opt_tok.text).to_owned();
            let condition =
                cur.read_ops(m, &format!("{octx} ({}) condition block", opt_tok.text))?;
            // Option text: skip separator empties, then a bare-integer next token means the
            // text was empty and the consequence block count is already here (module docs).
            cur.skip_empty();
            let text_is_empty = match cur.peek_field() {
                Some(tok) => tok.text.parse::<i64>().is_ok(),
                None => true,
            };
            let option_text = if !text_is_empty {
                cur.next_field(&format!("{octx} text"))?.text.replace('_', " ")
            } else {
                String::new()
            };
            let consequence =
                cur.read_ops(m, &format!("{octx} ({}) consequence block", opt_tok.text))?;
            // Jump target: `.` when the option has no fifth field; the token is always written.
            let jump = cur.next_field(&format!("{octx} jump target"))?.text;
            {
                let mut option = vec![
                    Value::String(opt.clone()),
                    block_json(&condition),
                    Value::String(option_text),
                    block_json(&consequence),
                ];
                if jump != "." {
                    option.push(Value::String(jump.replace('_', " ")));
                }
                option_values.push(Value::Array(option));
            }
            blocks.push(TxtBlock {
                table: MENUS_TABLE.to_owned(),
                id: id.clone(),
                label: format!("{MENUS_TABLE}/{name}/{opt}/condition"),
                ops: condition,
            });
            blocks.push(TxtBlock {
                table: MENUS_TABLE.to_owned(),
                id: id.clone(),
                label: format!("{MENUS_TABLE}/{name}/{opt}/consequence"),
                ops: consequence,
            });
        }
        if let Some(records) = records.as_deref_mut() {
            let enter_json = block_json(&enter_ops);
            records.push((
                id.clone(),
                Value::Array(vec![
                    Value::String(name.clone()),
                    Value::from(flags_value),
                    Value::String(menu_text.clone()),
                    Value::String(menu_mesh.clone()),
                    enter_json,
                    Value::Object(
                        [("list".to_owned(), Value::Array(option_values.clone()))]
                            .into_iter()
                            .collect(),
                    ),
                ]),
            ));
        }
    }
    cur.skip_empty();
    if let Some(extra) = cur.toks.get(cur.pos) {
        return Err(format!(
            "menus.txt line {}: unexpected token `{}` after the declared {count} menus",
            extra.line, extra.text
        ));
    }
    Ok((ids, blocks))
}

/// Parses every dialog line (condition + consequence blocks) of `conversation.txt`.
/// Only non-empty blocks are emitted; a line's index within its input state is counted
/// whether or not either of its blocks is emitted.
pub fn parse_dialogs(text: &str, m: &TxtMod) -> Result<ParsedOps, String> {
    scan_dialogs(text, m, None)
}

/// Dialog records as atlas values `{list: [speaker, input state, condition, text,
/// output state, consequence]}` plus a seventh voice-over element when the line carries a
/// real voice-over token (`module_dialogs.py`; the schema marks it optional). State tokens
/// in the file are indices into `dialog_states.txt`; when the folder has no such list the
/// names come from the `dlga_<in>:<out>` id token (its output duplicate suffix dropped).
/// The record id is the full `dlga_…` file token.
pub fn parse_dialog_records(text: &str, m: &TxtMod) -> Result<Vec<(String, Value)>, String> {
    let mut records = Vec::new();
    scan_dialogs(text, m, Some(&mut records))?;
    Ok(records)
}

fn scan_dialogs(
    text: &str,
    m: &TxtMod,
    mut records: Option<&mut Vec<(String, Value)>>,
) -> Result<ParsedOps, String> {
    let lines: Vec<&str> = text.lines().collect();
    let header = lines.first().map(|l| l.trim()).unwrap_or("");
    if header != "dialogsfile version 2" {
        return Err(format!(
            "conversation.txt line 1: expected `dialogsfile version 2`, got `{header}`"
        ));
    }
    if lines.len() < 2 {
        return Err("conversation.txt line 2: missing dialog line count".to_owned());
    }
    let count_tok = lines[1].trim();
    let count_i: i64 = count_tok.parse().map_err(|_| {
        format!("conversation.txt line 2: expected dialog line count, got `{count_tok}`")
    })?;
    let count = usize::try_from(count_i)
        .map_err(|_| format!("conversation.txt line 2: negative dialog line count {count_i}"))?;
    if lines.len() < 2 + count {
        return Err(format!(
            "conversation.txt line {}: expected {count} dialog lines, file ended after {}",
            lines.len() + 1,
            lines.len() - 2
        ));
    }
    if let Some((extra, _)) = lines[2 + count..]
        .iter()
        .enumerate()
        .find(|(_, line)| !line.trim().is_empty())
    {
        return Err(format!(
            "conversation.txt line {}: unexpected extra dialog line (header declares {count})",
            3 + count + extra
        ));
    }

    let mut blocks = Vec::new();
    let mut per_state: BTreeMap<String, usize> = BTreeMap::new();
    for (idx, line) in lines[2..2 + count].iter().enumerate() {
        let lineno = idx + 3;
        let ctx = format!("conversation.txt line {lineno}");
        if line.trim().is_empty() {
            return Err(format!("{ctx}: empty dialog line"));
        }
        let mut cur = Cursor::new(
            line.split(' ')
                .map(|tok| Tok {
                    text: tok.to_owned(),
                    line: lineno,
                })
                .collect(),
        );
        let id_tok = cur.next_field(&ctx)?;
        let dialog_id = id_tok.text.clone();
        let id_core = dialog_id.strip_prefix("dlga_").unwrap_or(&dialog_id);
        let Some((state, output_part)) = id_core.split_once(':') else {
            return Err(format!(
                "{ctx}: dialog id `{dialog_id}` has no `<state>:<output>` form"
            ));
        };
        let state = state.to_owned();
        let dctx = format!("{ctx} ({dialog_id})");

        let speaker = cur.next_field(&format!("{dctx} speaker"))?;
        check_header_int(&speaker, &dctx, "speaker")?;
        let speaker_value: u64 = speaker.text.parse().map_err(|_| {
            format!(
                "{dctx} line {}: speaker `{}` does not fit an unsigned 64-bit integer",
                speaker.line, speaker.text
            )
        })?;
        let input_state = cur.next_field(&format!("{dctx} input state"))?;
        check_header_int(&input_state, &dctx, "input state index")?;
        let input_name = dialog_state_name(m, &input_state, &dctx, &state)?;
        let condition = cur.read_ops(m, &format!("{dctx} condition block"))?;

        // Text is positional: an empty token is an empty text, which the kit writer then
        // follows with a literal NO_TEXT sentinel token.
        let text_tok = cur.next_raw(&format!("{dctx} text"))?;
        if text_tok.text.is_empty() && cur.toks.get(cur.pos).is_some_and(|t| t.text == "NO_TEXT") {
            cur.pos += 1;
        }
        let dialog_text = text_tok.text.replace('_', " ");

        let output_state = cur.next_field(&format!("{dctx} output state"))?;
        check_header_int(&output_state, &dctx, "output state index")?;
        let output_name =
            dialog_state_name(m, &output_state, &dctx, output_state_part(output_part))?;
        let consequence = cur.read_ops(m, &format!("{dctx} consequence block"))?;
        // Voice-over token (`NO_VOICEOVER` sentinel when absent in the source); tolerate a
        // hand-written line that ends right after the consequence block.
        let mut voice_over: Option<String> = None;
        if cur.pos < cur.toks.len() {
            let voice = cur.next_raw(&format!("{dctx} voice-over"))?.text;
            if !voice.is_empty() && voice != "NO_VOICEOVER" {
                voice_over = Some(voice);
            }
        }
        cur.skip_empty();
        if let Some(extra) = cur.toks.get(cur.pos) {
            return Err(format!(
                "{dctx}: unexpected extra token `{}` on the dialog line",
                extra.text
            ));
        }

        let n = per_state.entry(state.clone()).or_insert(0);
        let label_base = format!("{DIALOGS_TABLE}/{state}[{n}]");
        *n += 1;
        if let Some(records) = records.as_deref_mut() {
            let mut fields = vec![
                Value::from(speaker_value),
                Value::String(input_name.clone()),
                block_json(&condition),
                Value::String(dialog_text.clone()),
                Value::String(output_name.clone()),
                block_json(&consequence),
            ];
            if let Some(voice) = &voice_over {
                fields.push(Value::String(voice.clone()));
            }
            records.push((
                dialog_id.clone(),
                Value::Object([("list".to_owned(), Value::Array(fields))].into_iter().collect()),
            ));
        }
        if !condition.is_empty() {
            blocks.push(TxtBlock {
                table: DIALOGS_TABLE.to_owned(),
                id: dialog_id.clone(),
                label: format!("{label_base}/condition"),
                ops: condition,
            });
        }
        if !consequence.is_empty() {
            blocks.push(TxtBlock {
                table: DIALOGS_TABLE.to_owned(),
                id: dialog_id.clone(),
                label: format!("{label_base}/consequence"),
                ops: consequence,
            });
        }
    }
    Ok(ParsedOps {
        table: DIALOGS_TABLE.to_owned(),
        blocks,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RawArg;
    use std::collections::BTreeMap;

    fn tagged(tag: u64, index: u64) -> String {
        ((tag << 56) | index).to_string()
    }

    fn test_mod() -> TxtMod {
        let mut ids = BTreeMap::new();
        ids.insert(
            "menus".to_owned(),
            vec!["menu_camp".to_owned(), "menu_town".to_owned()],
        );
        TxtMod {
            variables: vec!["g_x".to_owned()],
            ids,
            ..TxtMod::default()
        }
    }

    /// Kit spacing verbatim: every writer write adds its own spaces, hence the double
    /// spaces. Menu 1 has an empty enter block, one real option and one whose text is
    /// empty (four spaces between the condition and consequence counts); menu 2 has an
    /// empty menu text, a bare `try_end`-only enter block and no options.
    fn mini_menus() -> String {
        format!(
            "menusfile version 1\n 2\n\
             menu_camp 0 Welcome_in none 0 2\n\
             \x20mno_go  1 31 2 {var} 0  Go_now  1 2060 1 {mnu}  .  mno_back  0    0  . \n\
             menu_town 512  none 1 4 0 0\n\n",
            var = tagged(2, 0),
            mnu = tagged(12, 1),
        )
    }

    #[test]
    fn menus_ids_blocks_and_labels() {
        let text = mini_menus();
        let m = test_mod();
        assert_eq!(
            menu_ids(&text),
            vec!["menu_camp".to_owned(), "menu_town".to_owned()]
        );
        let parsed = parse_menus(&text, &m).expect("mini menus parse");
        assert_eq!(parsed.table, "menus");
        let seen: Vec<(&str, &str, Vec<u64>)> = parsed
            .blocks
            .iter()
            .map(|b| {
                (
                    b.label.as_str(),
                    b.id.as_str(),
                    b.ops.iter().map(|o| o.code).collect(),
                )
            })
            .collect();
        assert_eq!(
            seen,
            vec![
                ("menus/camp/enter", "menu_camp", vec![]),
                ("menus/camp/go/condition", "menu_camp", vec![31]),
                ("menus/camp/go/consequence", "menu_camp", vec![2060]),
                ("menus/camp/back/condition", "menu_camp", vec![]),
                ("menus/camp/back/consequence", "menu_camp", vec![]),
                ("menus/town/enter", "menu_town", vec![4]),
            ]
        );
        // Operands resolve through the mod: $g_x by variable order, the menu by file order.
        assert_eq!(
            parsed.blocks[1].ops[0].args,
            vec![RawArg::Str("$g_x".to_owned()), RawArg::Int(0)]
        );
        assert_eq!(
            parsed.blocks[2].ops[0].args,
            vec![RawArg::Str("menu_town".to_owned())]
        );
        assert!(parsed.blocks.iter().all(|b| b.table == "menus"));
    }

    #[test]
    fn menus_errors_name_the_menu() {
        // Declares one option but the file ends right after the option count.
        let text = "menusfile version 1\n1\nmenu_camp 0 Welcome_in none 0 1\n";
        let err = parse_menus(text, &TxtMod::default()).expect_err("truncated menu must fail");
        assert!(err.contains("menu_camp"), "error names the menu: {err}");
        assert!(err.contains("line 3"), "error names the file line: {err}");
    }

    /// Three dialog lines in kit spacing (plus one single-space line): an empty condition,
    /// an empty text written out as empty + `NO_TEXT`, and a second state.
    fn mini_dialogs() -> String {
        concat!(
            "dialogsfile version 2\n3\n",
            "dlga_start:close_window 4095 0  0 Hello_there  6  1 4 0 NO_VOICEOVER \n",
            "dlga_start:town 4095 0  1 31 2 1 0  NO_TEXT  7  0 NO_VOICEOVER \n",
            "dlga_town:close_window 4095 9 1 4 0 Hi 6 1 5 0 VOICE1\n",
        )
        .to_owned()
    }

    #[test]
    fn dialogs_blocks_labels_and_state_indexes() {
        let parsed =
            parse_dialogs(&mini_dialogs(), &TxtMod::default()).expect("mini dialogs parse");
        assert_eq!(parsed.table, "dialogs");
        let seen: Vec<(&str, &str, Vec<u64>)> = parsed
            .blocks
            .iter()
            .map(|b| {
                (
                    b.label.as_str(),
                    b.id.as_str(),
                    b.ops.iter().map(|o| o.code).collect(),
                )
            })
            .collect();
        // Empty blocks are dropped; [n] counts lines within the state, blocks or not.
        assert_eq!(
            seen,
            vec![
                (
                    "dialogs/start[0]/consequence",
                    "dlga_start:close_window",
                    vec![4]
                ),
                ("dialogs/start[1]/condition", "dlga_start:town", vec![31]),
                (
                    "dialogs/town[0]/condition",
                    "dlga_town:close_window",
                    vec![4]
                ),
                (
                    "dialogs/town[0]/consequence",
                    "dlga_town:close_window",
                    vec![5]
                ),
            ]
        );
        assert_eq!(
            parsed.blocks[1].ops[0].args,
            vec![RawArg::Int(1), RawArg::Int(0)]
        );
        assert!(parsed.blocks.iter().all(|b| b.table == "dialogs"));
    }

    #[test]
    fn dialogs_errors_name_the_line() {
        // No `<state>:<output>` form in the dialog id of the first line.
        let text = "dialogsfile version 2\n1\ndlga_start 4095 0 0 Hi 6 0 NO_VOICEOVER\n";
        let err =
            parse_dialogs(text, &TxtMod::default()).expect_err("colon-less dialog id must fail");
        assert!(err.contains("line 3"), "error names the dialog line: {err}");
        assert!(
            err.contains("dlga_start"),
            "error names the dialog id: {err}"
        );

        // Header declares two lines but only one is present.
        let text =
            "dialogsfile version 2\n2\ndlga_start:close_window 4095 0 0 Hi 6 0 NO_VOICEOVER\n";
        let err = parse_dialogs(text, &TxtMod::default()).expect_err("short dialog file must fail");
        assert!(
            err.contains("expected 2 dialog lines"),
            "error explains the count: {err}"
        );
    }

    #[test]
    fn menu_records_keep_scalars_and_jump_text() {
        use serde_json::json;
        let got = parse_menu_records(&mini_menus(), &test_mod()).expect("menu records parse");
        assert_eq!(got[0].0, "menu_camp");
        assert_eq!(
            got[0].1,
            json!(["camp", 0, "Welcome in", "none", {"list": []},
                   {"list": [["go", {"list": [[31, "$g_x", 0]]}, "Go now",
                              {"list": [[2060, "menu_town"]]}],
                             ["back", {"list": []}, "", {"list": []}]]}])
        );
        // Empty menu text token, non-empty mesh, no options.
        assert_eq!(
            got[1].1,
            json!(["town", 512, "", "none", {"list": [4]}, {"list": []}])
        );
    }

    #[test]
    fn dialog_records_keep_scalars_states_and_voice() {
        use serde_json::json;
        let got = parse_dialog_records(&mini_dialogs(), &TxtMod::default()).expect("dialog records parse");
        assert_eq!(got[0].0, "dlga_start:close_window");
        assert_eq!(
            got[0].1,
            json!({"list": [4095, "start", {"list": []}, "Hello there", "close_window",
                             {"list": [4]}]})
        );
        // Empty text (empty token + NO_TEXT) stays empty; NO_VOICEOVER omits field 7.
        assert_eq!(got[1].1["list"][3], json!(""));
        assert_eq!(got[1].1["list"].as_array().unwrap().len(), 6);
        // A real voice-over token is field 7, verbatim.
        assert_eq!(got[2].1["list"][6], json!("VOICE1"));
        // State indices resolve through dialog_states.txt when the folder lists them.
        let m = TxtMod {
            dialog_states: vec!["start".to_owned(), "other".to_owned()],
            ..Default::default()
        };
        let got = parse_dialog_records(&mini_dialogs(), &m).expect("dialog records parse with states");
        assert_eq!(got[2].1["list"][1], json!("town"), "input index 9 (unlisted) falls back to the token");
        assert_eq!(got[0].1["list"][1], json!("start"), "input index 0 uses the state list");
    }

    #[test]
    fn negative_dialog_state_index_is_an_error() {
        // -1 used to fall back to the dlga_ token name like any unlisted index,
        // silently accepting a corrupt state index in the record value.
        let text = "dialogsfile version 2\n1\ndlga_start:close_window 4095 -1 0 Hi 6 0 NO_VOICEOVER\n";
        let err = parse_dialog_records(text, &TxtMod::default())
            .expect_err("negative state index must fail");
        assert!(err.contains("negative dialog state index"), "{err}");
    }

    #[test]
    fn empty_files_are_errors_not_empty_results() {
        assert!(parse_menus("", &TxtMod::default()).is_err());
        assert!(parse_dialogs("", &TxtMod::default()).is_err());
        assert!(menu_ids("").is_empty());
    }
}

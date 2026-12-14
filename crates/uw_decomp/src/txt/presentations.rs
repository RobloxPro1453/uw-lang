//! `presentations.txt` -> operation blocks (kit `process_presentations.py` format).
//!
//! Layout (writer side: `process_presentations.py` + `save_simple_triggers` in
//! `process_operations.py`):
//!
//! ```text
//! presentationsfile version 1
//!  <presentation count>
//! prsnt_<id> <flags> <mesh index> <trigger count>
//! <event as float, e.g. -60.000000> <statement block>
//! ...
//! ```
//!
//! A presentation trigger is a *simple* trigger `[event, body]`: unlike a full
//! trigger it has no separate condition block, only the one statement block that
//! runs on the event (`ti_on_presentation_load` = -60, `_run` = -61,
//! `_event_state_change` = -62, `_mouse_enter_leave` = -63, `_mouse_press` = -64).
//! That single block is emitted as the trigger's `consequence` block. The id is
//! the file token verbatim (`prsnt_<name>`), matching the atlas `id` field and
//! what `TxtMod::resolve` hands back for a `prsnt` operand; the atlas `name` is
//! the same token without the prefix.

use serde_json::Value;

use super::ops::{block_json, num_json, read_block};
use super::{ParsedOps, TxtBlock, TxtMod};

const TABLE: &str = "presentations";
const PREFIX: &str = "prsnt_";

/// Presentation ids in file order.
pub fn presentation_ids(text: &str) -> Vec<String> {
    let toks: Vec<&str> = text.split_whitespace().collect();
    let (mut pos, count) = match header_and_count(&toks) {
        Ok(v) => v,
        Err(_) => return Vec::new(),
    };
    let mut ids = Vec::new();
    let mut index: i64 = 0;
    loop {
        match count {
            Some(c) => {
                if index >= c {
                    break;
                }
            }
            None => {
                if pos >= toks.len() {
                    break;
                }
            }
        }
        let Some(id) = toks.get(pos).copied() else {
            break;
        };
        if !is_id(id) {
            break;
        }
        ids.push(id.to_owned());
        pos += 1;
        // flags, mesh index, trigger count.
        let mut trigger_count: i64 = 0;
        let mut ok = true;
        for field in 0..3 {
            match toks.get(pos).and_then(|t| t.parse::<i64>().ok()) {
                Some(v) => {
                    if field == 2 {
                        trigger_count = v;
                    }
                    pos += 1;
                }
                None => {
                    ok = false;
                    break;
                }
            }
        }
        if !ok || trigger_count < 0 {
            break;
        }
        let mut complete = true;
        for _ in 0..trigger_count {
            match toks.get(pos).and_then(|t| t.parse::<f64>().ok()) {
                Some(event) if event.is_finite() && event.fract() == 0.0 => pos += 1,
                _ => {
                    complete = false;
                    break;
                }
            }
            match block_end(&toks, pos, "") {
                Ok(end) => pos = end,
                Err(_) => {
                    complete = false;
                    break;
                }
            }
        }
        if !complete {
            break;
        }
        index += 1;
    }
    ids
}

pub fn parse_presentations(text: &str, m: &TxtMod) -> Result<ParsedOps, String> {
    let toks: Vec<&str> = text.split_whitespace().collect();
    let (mut pos, count) = header_and_count(&toks)?;
    let mut blocks = Vec::new();
    let mut index: i64 = 0;
    loop {
        match count {
            Some(c) => {
                if index >= c {
                    break;
                }
            }
            None => {
                if pos >= toks.len() {
                    break;
                }
            }
        }
        let id_tok = toks.get(pos).copied().ok_or_else(|| {
            format!("presentations.txt: presentation #{index}: missing presentation id")
        })?;
        if !is_id(id_tok) {
            return Err(format!(
                "presentations.txt: presentation #{index}: expected a `{PREFIX}...` id, got `{id_tok}`"
            ));
        }
        let id = id_tok.to_owned();
        pos += 1;
        // flags (presentation[1]) and background mesh index (presentation[2]):
        // written as `%d` by the kit, not operation blocks, so they are skipped.
        for field in ["flags", "mesh"] {
            let tok = toks
                .get(pos)
                .copied()
                .ok_or_else(|| format!("presentations.txt: presentation {id}: missing {field}"))?;
            tok.parse::<i64>().map_err(|_| {
                format!("presentations.txt: presentation {id}: invalid {field} `{tok}`")
            })?;
            pos += 1;
        }
        let tc_tok = toks.get(pos).copied().ok_or_else(|| {
            format!("presentations.txt: presentation {id}: missing trigger count")
        })?;
        let trigger_count: i64 = tc_tok.parse().map_err(|_| {
            format!("presentations.txt: presentation {id}: invalid trigger count `{tc_tok}`")
        })?;
        if trigger_count < 0 {
            return Err(format!(
                "presentations.txt: presentation {id}: negative trigger count {trigger_count}"
            ));
        }
        pos += 1;
        for trigger in 0..trigger_count {
            let ctx = format!("presentations.txt: presentation {id} trigger[{trigger}]");
            let event_tok = toks
                .get(pos)
                .copied()
                .ok_or_else(|| format!("{ctx}: missing event kind"))?;
            let event: f64 = event_tok
                .parse()
                .map_err(|_| format!("{ctx}: invalid event kind `{event_tok}`"))?;
            if !event.is_finite() || event.fract() != 0.0 {
                return Err(format!("{ctx}: invalid event kind `{event_tok}`"));
            }
            pos += 1;
            let start = pos;
            let end = block_end(&toks, pos, &ctx)?;
            let nums: Vec<i64> = toks[start..end]
                .iter()
                .map(|t| t.parse::<i64>())
                .collect::<Result<_, _>>()
                .map_err(|_| format!("{ctx}: invalid integer in operation block"))?;
            let mut zp = 0usize;
            let ops = read_block(&nums, &mut zp, m).map_err(|e| format!("{ctx}: {e}"))?;
            if zp != nums.len() {
                return Err(format!("{ctx}: operation block length mismatch"));
            }
            pos = end;
            blocks.push(TxtBlock {
                table: TABLE.to_string(),
                id: id.clone(),
                // The event kind is part of the trigger's identity: two triggers with the same
                // body at the same position but different events must not look alike in output.
                label: format!("{TABLE}/{id}/trigger[{trigger}]@{}/consequence", event as i64),
                ops,
            });
        }
        index += 1;
    }
    if let Some(c) = count {
        if pos < toks.len() {
            return Err(format!(
                "presentations.txt: trailing tokens after {c} presentations (next: `{}`)",
                toks[pos]
            ));
        }
    }
    Ok(ParsedOps {
        table: TABLE.to_string(),
        blocks,
    })
}

/// Presentation records as atlas values `[name, flags, background mesh index,
/// {list: [[event, block], …]}]` (`module_presentations.py`); the name drops the `prsnt_`
/// prefix and the id keeps it, matching the atlas entry id. The mesh stays the integer index
/// the kit writes (the schema prints it as a `meshes` reference).
pub fn parse_presentation_records(text: &str, m: &TxtMod) -> Result<Vec<(String, Value)>, String> {
    let toks: Vec<&str> = text.split_whitespace().collect();
    let (mut pos, count) = header_and_count(&toks)?;
    let mut out = Vec::new();
    let mut index: i64 = 0;
    loop {
        match count {
            Some(c) => {
                if index >= c {
                    break;
                }
            }
            None => {
                if pos >= toks.len() {
                    break;
                }
            }
        }
        let id_tok = toks.get(pos).copied().ok_or_else(|| {
            format!("presentations.txt: presentation #{index}: missing presentation id")
        })?;
        if !is_id(id_tok) {
            return Err(format!(
                "presentations.txt: presentation #{index}: expected a `{PREFIX}...` id, got `{id_tok}`"
            ));
        }
        let id = id_tok.to_owned();
        pos += 1;
        let mut scalars = [0i64; 2]; // flags, background mesh index
        for (slot, field) in scalars.iter_mut().zip(["flags", "mesh"]) {
            let tok = toks
                .get(pos)
                .copied()
                .ok_or_else(|| format!("presentations.txt: presentation {id}: missing {field}"))?;
            *slot = tok.parse::<i64>().map_err(|_| {
                format!("presentations.txt: presentation {id}: invalid {field} `{tok}`")
            })?;
            pos += 1;
        }
        let tc_tok = toks.get(pos).copied().ok_or_else(|| {
            format!("presentations.txt: presentation {id}: missing trigger count")
        })?;
        let trigger_count: i64 = tc_tok.parse().map_err(|_| {
            format!("presentations.txt: presentation {id}: invalid trigger count `{tc_tok}`")
        })?;
        if trigger_count < 0 {
            return Err(format!(
                "presentations.txt: presentation {id}: negative trigger count {trigger_count}"
            ));
        }
        pos += 1;
        let mut triggers = Vec::with_capacity(trigger_count.min(8192) as usize);
        for trigger in 0..trigger_count {
            let ctx = format!("presentations.txt: presentation {id} trigger[{trigger}]");
            let event_tok = toks
                .get(pos)
                .copied()
                .ok_or_else(|| format!("{ctx}: missing event kind"))?;
            let event: f64 = event_tok
                .parse()
                .map_err(|_| format!("{ctx}: invalid event kind `{event_tok}`"))?;
            if !event.is_finite() || event.fract() != 0.0 {
                return Err(format!("{ctx}: invalid event kind `{event_tok}`"));
            }
            pos += 1;
            let start = pos;
            let end = block_end(&toks, pos, &ctx)?;
            let nums: Vec<i64> = toks[start..end]
                .iter()
                .map(|t| t.parse::<i64>())
                .collect::<Result<_, _>>()
                .map_err(|_| format!("{ctx}: invalid integer in operation block"))?;
            let mut zp = 0usize;
            let ops = read_block(&nums, &mut zp, m).map_err(|e| format!("{ctx}: {e}"))?;
            if zp != nums.len() {
                return Err(format!("{ctx}: operation block length mismatch"));
            }
            pos = end;
            triggers.push(Value::Array(vec![num_json(event), block_json(&ops)]));
        }
        let name = id.strip_prefix(PREFIX).unwrap_or(&id).to_owned();
        out.push((
            id,
            Value::Array(vec![
                Value::String(name),
                Value::from(scalars[0]),
                Value::from(scalars[1]),
                Value::Object([("list".to_owned(), Value::Array(triggers))].into_iter().collect()),
            ]),
        ));
        index += 1;
    }
    if let Some(c) = count {
        if pos < toks.len() {
            return Err(format!(
                "presentations.txt: trailing tokens after {c} presentations (next: `{}`)",
                toks[pos]
            ));
        }
    }
    Ok(out)
}

fn is_id(tok: &str) -> bool {
    tok.starts_with(PREFIX) && tok.len() > PREFIX.len()
}

/// Skips the `presentationsfile version 1` header (when present) and returns the
/// position of the first presentation plus the declared count (`None` when the
/// file has neither header nor count and runs to EOF).
fn header_and_count(toks: &[&str]) -> Result<(usize, Option<i64>), String> {
    let Some(first) = toks.first().copied() else {
        return Err("presentations.txt: empty file (missing header)".to_string());
    };
    if first == "presentationsfile" {
        let version_tok = toks.get(2).copied();
        match (toks.get(1).copied(), version_tok) {
            (Some("version"), Some(v)) => {
                let version: i64 = v
                    .parse()
                    .map_err(|_| format!("presentations.txt: invalid version `{v}`"))?;
                if version != 1 {
                    return Err(format!(
                        "presentations.txt: unsupported version {version} (expected 1)"
                    ));
                }
            }
            _ => {
                return Err(
                    "presentations.txt: malformed header (expected `presentationsfile version 1`)"
                        .to_string(),
                );
            }
        }
        let tok = toks
            .get(3)
            .copied()
            .ok_or_else(|| "presentations.txt: missing presentation count".to_string())?;
        let count: i64 = tok
            .parse()
            .map_err(|_| format!("presentations.txt: invalid presentation count `{tok}`"))?;
        if count < 0 {
            return Err(format!(
                "presentations.txt: negative presentation count {count}"
            ));
        }
        return Ok((4, Some(count)));
    }
    if let Ok(count) = first.parse::<i64>() {
        if count < 0 {
            return Err(format!(
                "presentations.txt: negative presentation count {count}"
            ));
        }
        return Ok((1, Some(count)));
    }
    if is_id(first) {
        return Ok((0, None));
    }
    Err(format!(
        "presentations.txt: expected `presentationsfile version 1` header, got `{first}`"
    ))
}

/// Finds the end of one count-prefixed statement block starting at `pos`
/// (`count`, then `count` times `code argc operand*`), validating that every
/// token in the span is an integer. `ctx` prefixes every error message.
fn block_end(toks: &[&str], mut pos: usize, ctx: &str) -> Result<usize, String> {
    let count_tok = toks
        .get(pos)
        .copied()
        .ok_or_else(|| format!("{ctx}: missing operation block"))?;
    let count: i64 = count_tok
        .parse()
        .map_err(|_| format!("{ctx}: invalid operation count `{count_tok}`"))?;
    if count < 0 {
        return Err(format!("{ctx}: negative operation count {count}"));
    }
    pos += 1;
    for _ in 0..count {
        let code_tok = toks
            .get(pos)
            .copied()
            .ok_or_else(|| format!("{ctx}: unexpected end of operation block (code)"))?;
        let code: i64 = code_tok
            .parse()
            .map_err(|_| format!("{ctx}: invalid operation code `{code_tok}`"))?;
        if code < 0 {
            return Err(format!("{ctx}: negative operation code {code}"));
        }
        pos += 1;
        let argc_tok = toks
            .get(pos)
            .copied()
            .ok_or_else(|| format!("{ctx}: unexpected end of operation block (argc)"))?;
        let argc: i64 = argc_tok
            .parse()
            .map_err(|_| format!("{ctx}: invalid argument count `{argc_tok}`"))?;
        if argc < 0 {
            return Err(format!("{ctx}: negative argument count {argc}"));
        }
        pos += 1;
        for _ in 0..argc {
            let operand_tok = toks
                .get(pos)
                .copied()
                .ok_or_else(|| format!("{ctx}: unexpected end of operation block (operand)"))?;
            operand_tok
                .parse::<i64>()
                .map_err(|_| format!("{ctx}: invalid operand `{operand_tok}`"))?;
            pos += 1;
        }
    }
    Ok(pos)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{RawArg, RawOp};

    /// `prsnt_empty` has no triggers; `prsnt_two` has two.
    const MINI: &str = "\
presentationsfile version 1
 2
prsnt_empty 0 5 0

prsnt_two 3 7 2
-60.000000  2 4 0 31 2 1 2
-62.000000  1 4 0

";

    #[test]
    fn ids_in_file_order() {
        assert_eq!(presentation_ids(MINI), vec!["prsnt_empty", "prsnt_two"]);
    }

    #[test]
    fn parses_every_trigger_block() {
        let m = TxtMod::default();
        let parsed = parse_presentations(MINI, &m).expect("mini presentations parse");
        assert_eq!(parsed.table, "presentations");
        let got: Vec<(&str, &str, &str)> = parsed
            .blocks
            .iter()
            .map(|b| (b.table.as_str(), b.id.as_str(), b.label.as_str()))
            .collect();
        assert_eq!(
            got,
            vec![
                (
                    "presentations",
                    "prsnt_two",
                    "presentations/prsnt_two/trigger[0]@-60/consequence"
                ),
                (
                    "presentations",
                    "prsnt_two",
                    "presentations/prsnt_two/trigger[1]@-62/consequence"
                ),
            ]
        );
        assert_eq!(
            parsed.blocks[0].ops,
            vec![
                RawOp {
                    code: 4,
                    args: vec![]
                },
                RawOp {
                    code: 31,
                    args: vec![RawArg::Int(1), RawArg::Int(2)]
                },
            ]
        );
        assert_eq!(
            parsed.blocks[1].ops,
            vec![RawOp {
                code: 4,
                args: vec![]
            }]
        );
    }

    #[test]
    fn records_keep_flags_mesh_and_events() {
        use serde_json::json;
        let got = parse_presentation_records(MINI, &TxtMod::default()).expect("records parse");
        assert_eq!(got[0].0, "prsnt_empty");
        assert_eq!(got[0].1, json!(["empty", 0, 5, {"list": []}]));
        assert_eq!(got[1].0, "prsnt_two");
        assert_eq!(
            got[1].1,
            json!(["two", 3, 7, {"list": [[-60.0, {"list": [4, [31, 1, 2]]}],
                                        [-62.0, {"list": [4]}]]}])
        );
    }

    #[test]
    fn truncated_block_error_names_presentation_and_trigger() {
        // The second trigger declares 2 statements but the file ends after one.
        let text = "\
presentationsfile version 1
 1
prsnt_broken 0 1 2
-60.000000  1 4 0
-61.000000  2 4 0
";
        let m = TxtMod::default();
        let err = parse_presentations(text, &m).expect_err("truncated block must fail");
        assert!(
            err.contains("prsnt_broken"),
            "error must name the presentation: {err}"
        );
        assert!(
            err.contains("trigger[1]"),
            "error must name the trigger: {err}"
        );
    }
}

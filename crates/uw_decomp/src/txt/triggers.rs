//! `simple_triggers.txt` + `triggers.txt` + `mission_templates.txt` -> operation blocks.
//!
//! Formats are the kit writers', verified against `process_simple_triggers.py`,
//! `process_dialogs.py` (`save_triggers`) and `process_mission_tmps.py`:
//!
//! * `simple_triggers.txt`: header `simple_triggers_file version 1`, a record count, then per
//!   record one `%f` interval and ONE statement block (the block at atlas path `[1]`, labelled
//!   `.../ops` by the atlas extractor — there is no condition/consequence pair here).
//! * `triggers.txt`: header `triggersfile version 1`, a record count, then per record three
//!   `%f` timings (check, delay, rearm) and a condition block followed by a consequence block.
//!   Records carry no id token; the block id is the record index as a string.
//! * `mission_templates.txt`: header `missionsfile version 1`, a template count, then per
//!   template the tokens `mst_<name> <name> <flags> <type>`, the description token, a spawn
//!   group count with that many groups (5 integers, an item-override count, then that many
//!   item ids), a trigger count, and that many triggers (three `%f` timings plus condition
//!   and consequence blocks). Only the trigger blocks are returned; the other fields are
//!   skipped exactly by count.

use serde_json::Value;

use super::ops::{block_json, num_json, read_block};
use super::{ParsedOps, TxtBlock, TxtMod};
use crate::RawOp;

const SIMPLE_FILE: &str = "simple_triggers.txt";
const TRIGGERS_FILE: &str = "triggers.txt";
const MISSION_FILE: &str = "mission_templates.txt";

/// Token cursor over one `.txt` file. Tokens and their line numbers are kept so the
/// description of a mission template (written on the line right after the header tokens,
/// empty when the description is empty) can be told apart from the spawn-group count.
struct Cur<'a> {
    file: &'static str,
    toks: Vec<&'a str>,
    lines: Vec<usize>,
    /// `toks` parsed as integers (0 where a token is not one); aligned with `toks` so that
    /// [`read_block`] can run directly on this slice.
    ints: Vec<i64>,
    pos: usize,
}

impl<'a> Cur<'a> {
    fn new(text: &'a str, file: &'static str) -> Self {
        let mut toks = Vec::new();
        let mut lines = Vec::new();
        for (ln, line) in text.lines().enumerate() {
            for tok in line.split_whitespace() {
                toks.push(tok);
                lines.push(ln);
            }
        }
        let ints = toks.iter().map(|t| t.parse::<i64>().unwrap_or(0)).collect();
        Self {
            file,
            toks,
            lines,
            ints,
            pos: 0,
        }
    }

    fn err(&self, ctx: &str, msg: String) -> String {
        format!("{}: {ctx}: {msg}", self.file)
    }

    fn peek(&self) -> Option<&'a str> {
        self.toks.get(self.pos).copied()
    }

    fn peek_line(&self) -> Option<usize> {
        self.lines.get(self.pos).copied()
    }

    fn next_tok(&mut self, ctx: &str) -> Result<&'a str, String> {
        let tok = self
            .peek()
            .ok_or_else(|| self.err(ctx, "unexpected end of file".to_string()))?;
        self.pos += 1;
        Ok(tok)
    }

    fn next_int(&mut self, ctx: &str) -> Result<i64, String> {
        let tok = self.next_tok(ctx)?;
        tok.parse::<i64>().map_err(|_| {
            self.err(
                ctx,
                format!("expected an integer, got {tok:?} at token {}", self.pos - 1),
            )
        })
    }

    fn next_count(&mut self, ctx: &str) -> Result<usize, String> {
        let n = self.next_int(ctx)?;
        if n < 0 {
            return Err(self.err(ctx, format!("negative count {n}")));
        }
        Ok(n as usize)
    }

    /// One `%f` token (a timing/interval); its value is not needed for the blocks.
    fn next_float(&mut self, ctx: &str) -> Result<(), String> {
        self.next_f64(ctx).map(|_| ())
    }

    /// One `%f` token and its value (record fields keep the timings).
    fn next_f64(&mut self, ctx: &str) -> Result<f64, String> {
        let tok = self.next_tok(ctx)?;
        let v: f64 = tok.parse().map_err(|_| {
            self.err(
                ctx,
                format!("expected a number, got {tok:?} at token {}", self.pos - 1),
            )
        })?;
        // `inf`/`NaN` (and overflows like `1e999`) parse as f64 but have no JSON form:
        // `num_json` would silently turn them into `null` record fields.
        if !v.is_finite() {
            return Err(self.err(
                ctx,
                format!("expected a finite number, got {tok:?} at token {}", self.pos - 1),
            ));
        }
        Ok(v)
    }

    /// One count-prefixed statement block, decoded through `m`.
    fn block(&mut self, ctx: &str, m: &TxtMod) -> Result<Vec<RawOp>, String> {
        let start = self.pos;
        let mut pos = self.pos;
        let ops = read_block(&self.ints, &mut pos, m)
            .map_err(|e| self.err(ctx, format!("{e} (block starts at token {start})")))?;
        self.pos = pos;
        // `read_block` reads the integer slice; a non-integer token inside the range means the
        // stream desynced earlier — never let it pass as a silent 0 operand.
        for j in start..self.pos {
            if self.toks[j].parse::<i64>().is_err() {
                return Err(self.err(
                    ctx,
                    format!(
                        "non-integer token {:?} inside operation block at token {j}",
                        self.toks[j]
                    ),
                ));
            }
        }
        Ok(ops)
    }

    /// Skips one count-prefixed statement block without decoding it (id scans).
    fn skip_block(&mut self, ctx: &str) -> Result<(), String> {
        let count = self.next_count(ctx)?;
        for _ in 0..count {
            self.next_int(ctx)?;
            let argc = self.next_count(ctx)?;
            for _ in 0..argc {
                self.next_int(ctx)?;
            }
        }
        Ok(())
    }

    /// The `<name> version 1` header line plus the record count that follows it.
    fn header(&mut self, first: &str) -> Result<usize, String> {
        let ctx = "header";
        let got = self.next_tok(ctx)?;
        if got != first {
            return Err(self.err(ctx, format!("expected {first:?}, got {got:?}")));
        }
        let version = self.next_tok(ctx)?;
        if version != "version" {
            return Err(self.err(ctx, format!("expected \"version\", got {version:?}")));
        }
        let v = self.next_tok(ctx)?;
        if v != "1" {
            return Err(self.err(ctx, format!("unsupported version {v:?}")));
        }
        self.next_count("record count in header")
    }

    fn expect_eof(&self, ctx: &str) -> Result<(), String> {
        match self.peek() {
            Some(tok) => Err(self.err(
                ctx,
                format!("unexpected trailing token {tok:?} at token {}", self.pos),
            )),
            None => Ok(()),
        }
    }
}

/// Mission template ids (`mst_<name>` tokens) in file order. Best effort: a malformed file
/// yields the ids read up to the failure (this scan has no error channel).
pub fn mission_template_ids(text: &str) -> Vec<String> {
    let mut ids = Vec::new();
    let _ = walk_mission_templates(text, None, &mut ids, None);
    ids
}

/// Simple-trigger records as atlas values `[interval, block]` (`module_simple_triggers.py`);
/// the id is the record index as a string.
pub fn parse_simple_trigger_records(text: &str, m: &TxtMod) -> Result<Vec<(String, Value)>, String> {
    let mut cur = Cur::new(text, SIMPLE_FILE);
    let count = cur.header("simple_triggers_file")?;
    let mut out = Vec::with_capacity(count.min(8192));
    for i in 0..count {
        let ctx = format!("simple_triggers record {i}");
        let interval = cur.next_f64(&ctx)?;
        let ops = cur.block(&format!("{ctx} ops block"), m)?;
        out.push((
            i.to_string(),
            Value::Array(vec![num_json(interval), block_json(&ops)]),
        ));
    }
    cur.expect_eof("end of file")?;
    Ok(out)
}

/// Trigger records as atlas values `[check, delay, rearm, condition, consequence]`
/// (`module_triggers.py`); the id is the record index as a string.
pub fn parse_trigger_records(text: &str, m: &TxtMod) -> Result<Vec<(String, Value)>, String> {
    let mut cur = Cur::new(text, TRIGGERS_FILE);
    let count = cur.header("triggersfile")?;
    let mut out = Vec::with_capacity(count.min(8192));
    for i in 0..count {
        let ctx = format!("triggers record {i}");
        let check = cur.next_f64(&ctx)?;
        let delay = cur.next_f64(&ctx)?;
        let rearm = cur.next_f64(&ctx)?;
        let condition = cur.block(&format!("{ctx} condition block"), m)?;
        let consequence = cur.block(&format!("{ctx} consequence block"), m)?;
        out.push((
            i.to_string(),
            Value::Array(vec![
                num_json(check),
                num_json(delay),
                num_json(rearm),
                block_json(&condition),
                block_json(&consequence),
            ]),
        ));
    }
    cur.expect_eof("end of file")?;
    Ok(out)
}

/// Mission-template records as atlas values:
/// `[name, flags, type, description, {list: spawn groups}, {list: triggers}]`
/// (`module_mission_templates.py`); a spawn group is `[5 integers, {list: item overrides}]`
/// and a trigger is `[check, delay, rearm, condition, consequence]`. Underscore-encoded
/// description spaces are restored (the kit writer's `replace_spaces`).
pub fn parse_mission_template_records(
    text: &str,
    m: &TxtMod,
) -> Result<Vec<(String, Value)>, String> {
    let mut ids = Vec::new();
    let mut records = Vec::new();
    walk_mission_templates(text, Some(m), &mut ids, Some(&mut records))?;
    Ok(records)
}

pub fn parse_simple_triggers(text: &str, m: &TxtMod) -> Result<ParsedOps, String> {
    let mut cur = Cur::new(text, SIMPLE_FILE);
    let count = cur.header("simple_triggers_file")?;
    let mut blocks = Vec::new();
    for i in 0..count {
        let ctx = format!("simple_triggers record {i}");
        cur.next_float(&ctx)?; // interval
        let ops = cur.block(&format!("{ctx} ops block"), m)?;
        blocks.push(TxtBlock {
            table: "simple_triggers".to_string(),
            id: i.to_string(),
            label: format!("simple_triggers/{i}/ops"),
            ops,
        });
    }
    cur.expect_eof("end of file")?;
    Ok(ParsedOps {
        table: "simple_triggers".to_string(),
        blocks,
    })
}

pub fn parse_triggers(text: &str, m: &TxtMod) -> Result<ParsedOps, String> {
    let mut cur = Cur::new(text, TRIGGERS_FILE);
    let count = cur.header("triggersfile")?;
    let mut blocks = Vec::new();
    for i in 0..count {
        let ctx = format!("triggers record {i}");
        // check interval, delay, rearm
        cur.next_float(&ctx)?;
        cur.next_float(&ctx)?;
        cur.next_float(&ctx)?;
        let condition = cur.block(&format!("{ctx} condition block"), m)?;
        let consequence = cur.block(&format!("{ctx} consequence block"), m)?;
        blocks.push(TxtBlock {
            table: "triggers".to_string(),
            id: i.to_string(),
            label: format!("triggers/{i}/condition"),
            ops: condition,
        });
        blocks.push(TxtBlock {
            table: "triggers".to_string(),
            id: i.to_string(),
            label: format!("triggers/{i}/consequence"),
            ops: consequence,
        });
    }
    cur.expect_eof("end of file")?;
    Ok(ParsedOps {
        table: "triggers".to_string(),
        blocks,
    })
}

pub fn parse_mission_templates(text: &str, m: &TxtMod) -> Result<ParsedOps, String> {
    let mut ids = Vec::new();
    walk_mission_templates(text, Some(m), &mut ids, None)
}

/// Shared walk of `mission_templates.txt`: with `m` it collects the trigger blocks, without
/// it only fills `ids` (appended as each template header is read, so a failure mid-file
/// still leaves the ids seen so far).
fn walk_mission_templates(
    text: &str,
    m: Option<&TxtMod>,
    ids: &mut Vec<String>,
    mut records: Option<&mut Vec<(String, Value)>>,
) -> Result<ParsedOps, String> {
    let mut cur = Cur::new(text, MISSION_FILE);
    let count = cur.header("missionsfile")?;
    let mut blocks = Vec::new();
    for i in 0..count {
        let ctx = format!("mission_templates record {i}");
        let id = cur.next_tok(&ctx)?.to_string();
        ids.push(id.clone());
        let ctx = format!("mission_templates record {i} ({id})");
        let name = cur.next_tok(&ctx)?.to_string();
        let flags = cur.next_int(&format!("{ctx} flags"))?;
        let type_line = cur.peek_line().unwrap_or(usize::MAX);
        let mtype = cur.next_int(&format!("{ctx} type"))?;
        // Description: one token on the line after the header tokens; an empty description
        // writes no token at all, so the next token (the integer group count) decides: a
        // non-integer token still on the header line or the line right after it is the
        // description, an integer there means the description is empty. (A description that
        // is itself a bare integer cannot be told apart from the group count in this format.)
        let desc_here = matches!(cur.peek_line(), Some(l) if l <= type_line.saturating_add(1))
            && !matches!(cur.peek(), Some(t) if t.parse::<i64>().is_ok());
        let description = if desc_here {
            cur.next_tok(&format!("{ctx} description"))?.replace('_', " ")
        } else {
            String::new()
        };
        let groups = cur.next_count(&format!("{ctx} spawn-group count"))?;
        let mut group_values: Vec<Value> = Vec::new();
        for g in 0..groups {
            let gctx = format!("{ctx} spawn group {g}");
            let mut group: Vec<Value> = Vec::with_capacity(6);
            for _ in 0..5 {
                group.push(Value::from(cur.next_int(&gctx)?));
            }
            let overrides = cur.next_count(&format!("{gctx} item-override count"))?;
            let mut items = Vec::with_capacity(overrides.min(8192));
            for _ in 0..overrides {
                items.push(Value::from(cur.next_int(&format!("{gctx} item override"))?));
            }
            group.push(Value::Object(
                [("list".to_owned(), Value::Array(items))].into_iter().collect(),
            ));
            group_values.push(Value::Array(group));
        }
        let triggers = cur.next_count(&format!("{ctx} trigger count"))?;
        let mut trigger_values: Vec<Value> = Vec::new();
        for t in 0..triggers {
            let tctx = format!("{ctx} trigger {t}");
            let check = cur.next_f64(&tctx)?;
            let delay = cur.next_f64(&tctx)?;
            let rearm = cur.next_f64(&tctx)?;
            match m {
                Some(m) => {
                    let condition = cur.block(&format!("{tctx} condition block"), m)?;
                    let consequence = cur.block(&format!("{tctx} consequence block"), m)?;
                    trigger_values.push(Value::Array(vec![
                        num_json(check),
                        num_json(delay),
                        num_json(rearm),
                        block_json(&condition),
                        block_json(&consequence),
                    ]));
                    blocks.push(TxtBlock {
                        table: "mission_templates".to_string(),
                        id: id.clone(),
                        label: format!("mission_templates/{name}/trigger {t}/condition"),
                        ops: condition,
                    });
                    blocks.push(TxtBlock {
                        table: "mission_templates".to_string(),
                        id: id.clone(),
                        label: format!("mission_templates/{name}/trigger {t}/consequence"),
                        ops: consequence,
                    });
                }
                None => {
                    cur.skip_block(&format!("{tctx} condition block"))?;
                    cur.skip_block(&format!("{tctx} consequence block"))?;
                }
            }
        }
        if let Some(records) = records.as_deref_mut() {
            records.push((
                id.clone(),
                Value::Array(vec![
                    Value::String(name.clone()),
                    Value::from(flags),
                    Value::from(mtype),
                    Value::String(description.clone()),
                    Value::Object(
                        [("list".to_owned(), Value::Array(group_values.clone()))]
                            .into_iter()
                            .collect(),
                    ),
                    Value::Object(
                        [("list".to_owned(), Value::Array(trigger_values.clone()))]
                            .into_iter()
                            .collect(),
                    ),
                ]),
            ));
        }
    }
    cur.expect_eof("end of file")?;
    Ok(ParsedOps {
        table: "mission_templates".to_string(),
        blocks,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RawArg;

    const SIMPLE: &str = "simple_triggers_file version 1\n2\n24.000000 1 31 1 5\n0.500000 0\n";
    const TRIGGERS: &str =
        "triggersfile version 1\n1\n0.100000 0.000000 100.000000 1 132 0 1 1106 1 123\n";
    // Writer shape: header tokens, description line, `<groups> <group...>` (5 fields, an
    // override count, that many ids), trigger count, triggers. Second template has an empty
    // description (blank line) and no groups or triggers.
    const MISSION: &str = "missionsfile version 1\n2\nmst_test_battle test_battle 4 2\nTest_desc\n1 2 4100 256 0 3 2 55 66\n1\n1.000000 0.000000 0.000000 1 31 1 7 1 1106 0\nmst_bare bare 0 -1\n\n0\n0\n";

    #[test]
    fn simple_triggers_parse_one_ops_block_per_record() {
        let parsed = parse_simple_triggers(SIMPLE, &TxtMod::default()).expect("parses");
        assert_eq!(parsed.table, "simple_triggers");
        assert_eq!(parsed.blocks.len(), 2);
        assert_eq!(parsed.blocks[0].table, "simple_triggers");
        assert_eq!(parsed.blocks[0].id, "0");
        assert_eq!(parsed.blocks[0].label, "simple_triggers/0/ops");
        assert_eq!(parsed.blocks[0].ops.len(), 1);
        assert_eq!(parsed.blocks[0].ops[0].code, 31);
        assert_eq!(parsed.blocks[0].ops[0].args, vec![RawArg::Int(5)]);
        assert_eq!(parsed.blocks[1].id, "1");
        assert_eq!(parsed.blocks[1].label, "simple_triggers/1/ops");
        assert!(parsed.blocks[1].ops.is_empty());
    }

    #[test]
    fn triggers_parse_condition_and_consequence_blocks() {
        let parsed = parse_triggers(TRIGGERS, &TxtMod::default()).expect("parses");
        assert_eq!(parsed.table, "triggers");
        assert_eq!(parsed.blocks.len(), 2);
        assert_eq!(parsed.blocks[0].id, "0");
        assert_eq!(parsed.blocks[0].label, "triggers/0/condition");
        assert_eq!(parsed.blocks[0].ops.len(), 1);
        assert_eq!(parsed.blocks[0].ops[0].code, 132);
        assert!(parsed.blocks[0].ops[0].args.is_empty());
        assert_eq!(parsed.blocks[1].label, "triggers/0/consequence");
        assert_eq!(parsed.blocks[1].ops[0].code, 1106);
        assert_eq!(parsed.blocks[1].ops[0].args, vec![RawArg::Int(123)]);
    }

    #[test]
    fn mission_templates_skip_groups_and_read_trigger_blocks() {
        let parsed = parse_mission_templates(MISSION, &TxtMod::default()).expect("parses");
        assert_eq!(parsed.table, "mission_templates");
        assert_eq!(parsed.blocks.len(), 2);
        assert_eq!(parsed.blocks[0].id, "mst_test_battle");
        assert_eq!(
            parsed.blocks[0].label,
            "mission_templates/test_battle/trigger 0/condition"
        );
        assert_eq!(parsed.blocks[0].ops[0].code, 31);
        assert_eq!(parsed.blocks[0].ops[0].args, vec![RawArg::Int(7)]);
        assert_eq!(
            parsed.blocks[1].label,
            "mission_templates/test_battle/trigger 0/consequence"
        );
        assert_eq!(parsed.blocks[1].ops[0].code, 1106);
        assert!(parsed.blocks[1].ops[0].args.is_empty());
    }

    #[test]
    fn mission_template_ids_are_in_file_order_and_skip_blocks() {
        assert_eq!(
            mission_template_ids(MISSION),
            vec!["mst_test_battle".to_string(), "mst_bare".to_string()]
        );
    }

    #[test]
    fn records_keep_timings_and_scalars() {
        use serde_json::json;
        let got = parse_simple_trigger_records(SIMPLE, &TxtMod::default()).expect("parses");
        assert_eq!(got[0].0, "0");
        assert_eq!(got[0].1, json!([24.0, {"list": [[31, 5]]}]));
        assert_eq!(got[1].1, json!([0.5, {"list": []}]));

        let got = parse_trigger_records(TRIGGERS, &TxtMod::default()).expect("parses");
        assert_eq!(
            got[0].1,
            json!([0.1, 0.0, 100.0, {"list": [132]}, {"list": [[1106, 123]]}])
        );

        let got = parse_mission_template_records(MISSION, &TxtMod::default()).expect("parses");
        assert_eq!(got[0].0, "mst_test_battle");
        assert_eq!(
            got[0].1,
            json!(["test_battle", 4, 2, "Test desc",
                   {"list": [[2, 4100, 256, 0, 3, {"list": [55, 66]}]]},
                   {"list": [[1.0, 0.0, 0.0, {"list": [[31, 7]]}, {"list": [1106]}]]}])
        );
        // Empty description stays empty; no groups/triggers stay empty lists.
        assert_eq!(
            got[1].1,
            json!(["bare", 0, -1, "", {"list": []}, {"list": []}])
        );
    }

    #[test]
    fn truncated_simple_trigger_block_is_an_error_naming_file_and_record() {
        let text = "simple_triggers_file version 1\n1\n1.000000 2 31 1\n";
        let err = parse_simple_triggers(text, &TxtMod::default()).expect_err("must fail");
        assert!(err.contains("simple_triggers.txt"), "{err}");
        assert!(err.contains("record 0"), "{err}");
    }

    #[test]
    fn truncated_mission_template_is_an_error_naming_file_and_template() {
        // Group claims 2 item overrides but only one follows before the trigger count is
        // consumed as the second override, leaving the trigger blocks misaligned/truncated.
        let text = "missionsfile version 1\n1\nmst_test_battle test_battle 4 2\nTest_desc\n1 2 4100 256 0 3 2 55\n";
        let err = parse_mission_templates(text, &TxtMod::default()).expect_err("must fail");
        assert!(err.contains("mission_templates.txt"), "{err}");
        assert!(err.contains("mst_test_battle"), "{err}");
    }

    #[test]
    fn non_finite_timings_are_errors_not_null_fields() {
        // `inf` parses as f64 but has no JSON form; the record parsers used to
        // store it as `null` via `num_json` instead of failing.
        let err = parse_trigger_records(
            "triggersfile version 1\n1\ninf 0.000000 0.000000 0 0\n",
            &TxtMod::default(),
        )
        .expect_err("infinite check interval must fail");
        assert!(err.contains("triggers.txt"), "{err}");
        let err = parse_simple_trigger_records(
            "simple_triggers_file version 1\n1\nNaN 0\n",
            &TxtMod::default(),
        )
        .expect_err("NaN interval must fail");
        assert!(err.contains("simple_triggers.txt"), "{err}");
    }

    #[test]
    fn bad_header_is_an_error_naming_the_file() {
        let err =
            parse_triggers("nonsense version 1\n0\n", &TxtMod::default()).expect_err("must fail");
        assert!(err.contains("triggers.txt"), "{err}");
    }
}

//! `scripts.txt` -> operation blocks (kit `process_scripts.py` format).
//!
//! Layout: a `scriptsfile version 1` line, a script count, then per script a
//! `<name> <timing>` header (`-1`, or a `%f` float for timed scripts), one
//! count-prefixed ops line (see [`super::ops::read_block`]), and a blank line.

use serde_json::Value;

use super::ops::{block_json, read_block};
use super::{ParsedOps, TxtBlock, TxtMod};

/// Script ids in file order (header lines `name <timing>` before each block).
pub fn script_ids(text: &str) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    let mut i = skip_blank(&lines, 0);
    // Optional file header + count line.
    if i < lines.len() && lines[i].trim_start().starts_with("scriptsfile") {
        i = skip_blank(&lines, i + 1);
        if i < lines.len() {
            let t = lines[i].trim();
            if t.split_whitespace().count() == 1 && t.parse::<i64>().is_ok() {
                i += 1;
            }
        }
    }
    let mut ids = Vec::new();
    loop {
        i = skip_blank(&lines, i);
        if i >= lines.len() {
            break;
        }
        if let Some(name) = lines[i].split_whitespace().next() {
            ids.push(name.to_owned());
        }
        i += 1;
        // Skip the ops line (present even for a zero-operation script).
        if i < lines.len() {
            i += 1;
        }
    }
    ids
}

/// Parses every script block of `scripts.txt`; operands resolve through `m`.
pub fn parse_scripts(text: &str, m: &TxtMod) -> Result<ParsedOps, String> {
    let lines: Vec<&str> = text.lines().collect();
    let mut i = skip_blank(&lines, 0);
    if i >= lines.len() {
        return Err(
            "scripts.txt line 1: empty file, expected 'scriptsfile version 1' header".to_owned(),
        );
    }
    let header = lines[i].trim();
    if !header.starts_with("scriptsfile") {
        return Err(format!(
            "scripts.txt line {}: expected 'scriptsfile version 1' header, found '{header}'",
            i + 1
        ));
    }
    i = skip_blank(&lines, i + 1);
    if i >= lines.len() {
        return Err(format!(
            "scripts.txt line {}: expected script count after header, found end of file",
            i + 1
        ));
    }
    let count_line = lines[i].trim();
    let count: i64 = count_line.parse().map_err(|_| {
        format!(
            "scripts.txt line {}: expected script count, found '{count_line}'",
            i + 1
        )
    })?;
    if count < 0 {
        return Err(format!(
            "scripts.txt line {}: negative script count {count}",
            i + 1
        ));
    }
    i += 1;

    let mut blocks = Vec::with_capacity((count as usize).min(lines.len()));
    for n in 0..count as usize {
        i = skip_blank(&lines, i);
        if i >= lines.len() {
            return Err(format!(
                "scripts.txt: expected script #{} header at line {}, found end of file",
                n + 1,
                i + 1
            ));
        }
        let header_line = lines[i].trim();
        let toks: Vec<&str> = header_line.split_whitespace().collect();
        if toks.len() != 2 {
            return Err(format!(
                "scripts.txt line {}: malformed script header '{header_line}', expected '<name> <timing>'",
                i + 1
            ));
        }
        let name = toks[0];
        let timing = toks[1];
        if timing != "-1"
            && !(timing.parse::<f64>().is_ok_and(|t| t.is_finite())
                && timing.chars().any(|c| c.is_ascii_digit()))
        {
            return Err(format!(
                "scripts.txt line {}: script '{name}' has malformed timing '{timing}' (expected -1 or a float)",
                i + 1
            ));
        }
        let header_lineno = i + 1;
        i += 1;

        if i >= lines.len() {
            return Err(format!(
                "scripts.txt: script '{name}' (header line {header_lineno}): missing ops line, found end of file"
            ));
        }
        let ops_line = lines[i];
        let ops_lineno = i + 1;
        i += 1;
        if ops_line.trim().is_empty() {
            return Err(format!(
                "scripts.txt: script '{name}' (header line {header_lineno}): empty ops line at line {ops_lineno}"
            ));
        }
        let mut ints: Vec<i64> = Vec::new();
        for (ti, tok) in ops_line.split_whitespace().enumerate() {
            let v: i64 = tok.parse().map_err(|_| {
                format!(
                    "scripts.txt: script '{name}' (ops line {ops_lineno}): token {} '{tok}' is not an integer",
                    ti + 1
                )
            })?;
            ints.push(v);
        }
        let mut pos = 0usize;
        let ops = read_block(&ints, &mut pos, m).map_err(|e| {
            format!(
                "scripts.txt: script '{name}' (header line {header_lineno}, ops line {ops_lineno}): {e} (token {} of {})",
                pos + 1,
                ints.len()
            )
        })?;
        if pos != ints.len() {
            return Err(format!(
                "scripts.txt: script '{name}' (header line {header_lineno}, ops line {ops_lineno}): block consumed {pos} of {} tokens, trailing tokens left over",
                ints.len()
            ));
        }
        blocks.push(TxtBlock {
            table: "scripts".to_owned(),
            id: name.to_owned(),
            label: format!("scripts/{name}"),
            ops,
        });
    }

    i = skip_blank(&lines, i);
    if i < lines.len() {
        let extra = lines[i].trim();
        let shown: String = extra.chars().take(40).collect();
        return Err(format!(
            "scripts.txt line {}: unexpected content after {count} script(s): '{shown}'",
            i + 1
        ));
    }

    Ok(ParsedOps {
        table: "scripts".to_owned(),
        blocks,
    })
}

/// Script records as atlas-shaped values (`module_scripts.py` tuples): `[name, block]`, or
/// `[name, timing, block]` for a timed script (kit `process_scripts.py`: a list second element
/// writes `-1`, a float writes `%f` and the block is the third element). Record ids carry the
/// `script_` operand prefix; timings come from the header lines, in the same order
/// [`parse_scripts`] validates. Native ships only `-1` timings; a timed script's float is kept.
pub fn parse_script_records(text: &str, m: &TxtMod) -> Result<Vec<(String, Value)>, String> {
    let parsed = parse_scripts(text, m)?;
    let timings = script_timings(text);
    if timings.len() != parsed.blocks.len() {
        return Err(format!(
            "scripts.txt: {} script header timing(s) for {} script(s)",
            timings.len(),
            parsed.blocks.len()
        ));
    }
    let mut out = Vec::with_capacity(parsed.blocks.len());
    for (block, timing) in parsed.blocks.iter().zip(&timings) {
        let name = block.id.clone();
        let mut value = vec![Value::String(name.clone())];
        if timing != "-1" {
            let t: f64 = timing.parse().map_err(|_| {
                format!("scripts.txt: script '{name}' has malformed timing '{timing}'")
            })?;
            value.push(Value::from(t));
        }
        value.push(block_json(&block.ops));
        out.push((format!("script_{name}"), Value::Array(value)));
    }
    Ok(out)
}

/// The timing token of every script header (`<name> <timing>`), in file order.
fn script_timings(text: &str) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    let mut i = skip_blank(&lines, 0);
    if i < lines.len() && lines[i].trim_start().starts_with("scriptsfile") {
        i = skip_blank(&lines, i + 1);
        if i < lines.len() {
            let t = lines[i].trim();
            if t.split_whitespace().count() == 1 && t.parse::<i64>().is_ok() {
                i += 1;
            }
        }
    }
    let mut timings = Vec::new();
    loop {
        i = skip_blank(&lines, i);
        if i >= lines.len() {
            break;
        }
        if let Some(timing) = lines[i].split_whitespace().nth(1) {
            timings.push(timing.to_owned());
        }
        i += 1;
        if i < lines.len() {
            i += 1; // the ops line
        }
    }
    timings
}

fn skip_blank(lines: &[&str], mut i: usize) -> usize {
    while i < lines.len() && lines[i].trim().is_empty() {
        i += 1;
    }
    i
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RawArg;
    use std::collections::BTreeMap;

    fn sample() -> (String, TxtMod) {
        // tag 2 = variable 0 ($g_player_luck); tag 13 = script 1; tag 17 = local 0.
        let var_g = 2u64 << 56;
        let call_target = (13u64 << 56) | 1;
        let local0 = 17u64 << 56;
        let text = format!(
            "scriptsfile version 1\n2\ngame_start -1\n 2 2133 2 {var_g} 200 1 1 {call_target}\n\ncf_timely 0.250000\n 1 23 1 {local0}\n\n"
        );
        let m = TxtMod {
            variables: vec!["g_player_luck".to_owned()],
            ids: BTreeMap::from([(
                "scripts".to_owned(),
                vec![
                    "script_game_start".to_owned(),
                    "script_cf_timely".to_owned(),
                ],
            )]),
            ..Default::default()
        };
        (text, m)
    }

    #[test]
    fn ids_in_file_order() {
        let (text, _) = sample();
        assert_eq!(script_ids(&text), vec!["game_start", "cf_timely"]);
    }

    #[test]
    fn parses_blocks_and_resolves_operands() {
        let (text, m) = sample();
        let parsed = parse_scripts(&text, &m).expect("synthetic scripts.txt parses");
        assert_eq!(parsed.table, "scripts");
        assert_eq!(parsed.blocks.len(), 2);

        let first = &parsed.blocks[0];
        assert_eq!(first.table, "scripts");
        assert_eq!(first.id, "game_start");
        assert_eq!(first.label, "scripts/game_start");
        assert_eq!(
            first.ops,
            vec![
                crate::RawOp {
                    code: 2133,
                    args: vec![RawArg::Str("$g_player_luck".to_owned()), RawArg::Int(200)],
                },
                crate::RawOp {
                    code: 1,
                    args: vec![RawArg::Str("script_cf_timely".to_owned())],
                },
            ]
        );

        // Timed script: float timing in the header, block still follows.
        let second = &parsed.blocks[1];
        assert_eq!(second.id, "cf_timely");
        assert_eq!(second.label, "scripts/cf_timely");
        assert_eq!(
            second.ops,
            vec![crate::RawOp {
                code: 23,
                args: vec![RawArg::Str(":l0".to_owned())],
            }]
        );
    }

    #[test]
    fn records_are_atlas_shaped_with_timing() {
        use serde_json::json;
        let (text, m) = sample();
        let got = parse_script_records(&text, &m).expect("records parse");
        // Untimed: [name, block]; bare `3`-style zero-arg statements stay bare codes.
        assert_eq!(got[0].0, "script_game_start");
        assert_eq!(
            got[0].1,
            json!(["game_start", {"list": [[2133, "$g_player_luck", 200], [1, "script_cf_timely"]]}])
        );
        // Timed (0.250000 in the header): [name, timing, block].
        assert_eq!(got[1].0, "script_cf_timely");
        assert_eq!(got[1].1, json!(["cf_timely", 0.25, {"list": [[23, ":l0"]]}]));
    }

    #[test]
    fn truncated_block_errors_with_script_name() {
        let text = "scriptsfile version 1\n1\nbroken -1\n 2 2133 2 5\n";
        let err = parse_scripts(text, &TxtMod::default()).expect_err("truncated block must fail");
        assert!(err.contains("broken"), "error names the script: {err}");
        assert!(err.contains("ops line 4"), "error gives position: {err}");
    }

    #[test]
    fn trailing_tokens_error_with_script_name() {
        let text = "scriptsfile version 1\n1\nfat -1\n 1 3 0 99\n";
        let err = parse_scripts(text, &TxtMod::default()).expect_err("trailing tokens must fail");
        assert!(err.contains("fat"), "error names the script: {err}");
    }

    #[test]
    fn bad_timing_errors_with_script_name() {
        let text = "scriptsfile version 1\n1\nweird soon\n 0\n";
        let err = parse_scripts(text, &TxtMod::default()).expect_err("bad timing must fail");
        assert!(err.contains("weird"), "error names the script: {err}");
    }

    #[test]
    fn non_finite_timing_errors_with_script_name() {
        // `1e999` parses as f64 infinity and has a digit, so it used to pass as a
        // timed script and become a `null` timing in the record value.
        let text = "scriptsfile version 1\n1\nweird 1e999\n 0\n";
        let err = parse_scripts(text, &TxtMod::default()).expect_err("non-finite timing must fail");
        assert!(err.contains("weird"), "error names the script: {err}");
    }

    #[test]
    fn missing_script_errors_instead_of_skipping() {
        let text = "scriptsfile version 1\n2\nonly_one -1\n 0\n\n";
        let err = parse_scripts(text, &TxtMod::default()).expect_err("missing script must fail");
        assert!(err.contains("#2"), "error names expected position: {err}");
    }
}

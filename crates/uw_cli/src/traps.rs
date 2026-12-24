//! `uw_core::native::traps` over one record: where each block of it stands, which line is the modder's, and
//! whether a menu can be left.
use serde_json::Value as Json;
use uw_core::native::tidy::Exact;
use uw_core::native::traps::{self, Found, Stands};
use uw_core::native::{Arg, Native, Op, answers, read};
use uw_decomp::records::{self, Schema};

use crate::readable::{Project, from_json, to_raw};

/// The `ti_…` the block `want` of `value` runs on, and its place in the record.
fn stands(value: &Json, want: &Json, on: Option<f64>, path: &mut Vec<usize>) -> Option<(Option<f64>, Vec<usize>)> {
    if value == want {
        return Some((on, path.clone()));
    }
    let list = value.as_array().or_else(|| value.get("list")?.as_array())?;
    let on = list.first().and_then(Json::as_f64).filter(|first| *first < 0.0).or(on);
    list.iter().enumerate().find_map(|(n, inner)| {
        path.push(n);
        let found = stands(inner, want, on, path);
        path.pop();
        found
    })
}

/// Everything of `value` the engine punishes, block by block.
pub fn in_block(native: &Native, table: &str, id: &str, value: &Json, ops: &[Op]) -> Vec<Found> {
    let place = stands(value, &records::ops_to_json(&to_raw(ops.to_vec())), None, &mut Vec::new());
    let (on, path) = place.unwrap_or_default();
    let (script, menu) = (format!("script_{id}"), format!("mnu_{id}"));
    let opens = (table == "menus" && path == [4]).then_some(menu.as_str());
    traps::look(native, ops, &Stands { table, on, script: (table == "scripts").then_some(&script), opens })
}

/// A menu nothing leads out of.
pub fn stuck(native: &Native, value: &Json) -> Option<Found> {
    let options = value.get(5)?;
    let options = options.as_array().or_else(|| options.get("list")?.as_array())?;
    // code that cannot be read may be the way out: then nothing is said
    let leads: Vec<Vec<Op>> = options.iter().map(|option| from_json(option.get(3)?)).collect::<Option<_>>()?;
    // a menu that is the doors of a scene is left by them
    let door = options.iter().any(|option| option.as_array().is_some_and(|option| option.len() > 4));
    if door { None } else { traps::no_way_out(native, &from_json(value.get(4)?)?, &leads) }
}

/// Looks through a record that is not Native's own. An error comes back as the record's; the rest is kept for
/// [`Project::take_warnings`].
pub(crate) fn look(project: &Project, schema: &Schema, text: &str, script: Option<&str>, exact: &Exact, value: &Json, blocks: &[(String, Vec<Op>)]) -> Result<Vec<String>, String> {
    let native = project.native();
    let id = script.map(str::to_owned).or_else(|| value.get(0)?.as_str().map(str::to_owned)).unwrap_or_default();
    // where the record says it: its reader knows on which line each block starts
    let line_of = |block: &str, line: u32| {
        let mut here = |text: &str| if text == block { Err(format!("line {line}: here")) } else { Ok(Json::Null) };
        match records::parse_with_blocks(native.atlas(), schema, text, &mut here) {
            Err(said) => said.strip_prefix("line ").and_then(|said| said.split(':').next()?.parse().ok()).unwrap_or(1),
            Ok(_) => 1usize,
        }
    };
    let mut warned = Vec::new();
    for (block, ops) in blocks {
        let found = in_block(native, &schema.table, &id, value, ops);
        if found.is_empty() {
            continue;
        }
        let lined = read::lined(native, block, script, exact);
        // what is put in front of a block (`starts` of a menu) has no line
        let before = ops.len().saturating_sub(lined.len());
        for Found { id: trap, error, op, message } in found {
            if trap == "value-missing" && project.is_own_slip(&ops[op]) {
                continue;
            }
            let line = op.checked_sub(before).and_then(|op| lined.get(op)).map_or(1, |(line, _)| *line);
            if block.lines().nth(line.saturating_sub(1) as usize).is_some_and(|said| exact.line(said).is_some()) {
                continue;
            }
            let said = format!("line {}: {message}", line_of(block, line));
            if error {
                return Err(said);
            }
            if !warned.contains(&said) {
                warned.push(said);
            }
        }
    }
    for (block, ops) in blocks {
        for (line, name) in answers::never_asked(block) {
            let theirs = block.lines().nth(line).is_some_and(|said| exact.line(said).is_some());
            // a variable of the whole mod or of the game is asked for elsewhere
            let local = format!(":{name}");
            let is_local = ops.iter().flat_map(|op| &op.args).any(|arg| matches!(arg, Arg::Str(said) if *said == local));
            if !theirs && is_local {
                warned.push(format!("line {}: `{name}` is given a value here, and nothing asks for it afterwards", line_of(block, line as u32 + 1)));
            }
        }
    }
    if schema.table == "menus" {
        warned.extend(stuck(native, value).map(|found| format!("line 1: {}", found.message)));
    }
    Ok(warned)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every rule over the whole game: what fires is written down here, and nothing else may.
    #[test]
    fn the_games_own_code_sets_off_no_alarm() {
        let path = std::env::var_os("UW_ATLAS").map(std::path::PathBuf::from).unwrap_or_else(|| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/uw-staging/atlas.json"));
        // it is made from the kit, which is not in the repo
        let Ok(text) = std::fs::read_to_string(&path) else { return };
        let atlas = uw_atlas::Atlas::from_str(&text).expect("a whole atlas");
        let native = crate::readable::native(&atlas).expect("the kit's operations");
        let mut fired = Vec::new();
        let mut seen = 0;
        for block in uw_decomp::extract::all(&atlas) {
            let entry = &atlas.tables[&block.table].entries[block.index];
            let ops = crate::readable::to_native(&block.ops);
            let id = entry.name.clone().unwrap_or_default();
            seen += 1;
            fired.extend(in_block(&native, &block.table, &id, &entry.value, &ops).into_iter().map(|found| format!("{} {} {id} {}", found.id, block.table, block.index)));
        }
        for entry in &atlas.tables["menus"].entries {
            fired.extend(stuck(&native, &entry.value).map(|found| format!("{} {}", found.id, entry.name.as_deref().unwrap_or(""))));
        }
        assert!(seen > 4000, "{seen} blocks");
        // its makers forgot a value here and there; those very lines are let through (`Project::is_own_slip`)
        let slips = fired.extract_if(.., |fired| fired.starts_with("value-missing ")).count();
        assert!((1..100).contains(&slips), "{slips} slips");
        assert_eq!(fired, ["menu-without-way-out captivity_avoid_wilderness"]);
    }
}

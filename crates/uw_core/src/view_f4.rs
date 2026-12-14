//! F4 (ROADMAP F, plan §5 SAL-B02): assignment/arithmetic read back as core statements.
//!
//! The integrator wires this into `Viewer::line` as the fallback for the arithmetic family; until then
//! this module stands alone so parallel lanes never touch `view.rs`. One Native operation becomes one
//! line, always: no fusion (`store_add, :x, :x, 5` reads as `x = x + 5`, never silently `x += 5`), so
//! the block measure and a future `--verify` count lines against operations one-to-one.
//!
//! | Native op | UW line | Notes |
//! |---|---|---|
//! | `assign d, v` | `d = v` | first local write in a [`Scope`] reads `let d = v` |
//! | `val_add/sub/mul/div/mod d, v` | `d +=/-=/*=/ /=/%= v` | the compound assignments `AssignOp` has |
//! | `val_and/or d, v` | `d = d & v` / `d = d \| v` | no `&=`/`\|=` exists in the language |
//! | `val_lshift/rshift d, v` | `d = d << v` / `d = d >> v` | |
//! | `val_min/max d, v` | `d = math.min(d, v)` / `math.max(d, v)` | `std/math.uw`, no compiler word |
//! | `val_clamp d, lo, hi` | `d = math.clamp(d, lo, hi)` | std; the engine's upper bound is exclusive, std's is not (K3) |
//! | `store_add/sub/mul/div/mod/and/or d, a, b` | `d = a <op> b` | `let` on a first local write |
//! | `store_random_in_range d, lo, hi` | `d = math.random_in_range(lo, hi)` | the kit function, as UW already writes it |
//!
//! Places and values, matching `view.rs` where it already has a spelling: a local (`:x`) is its bare
//! name, a Native global (`$g_x`) is `global.g_x`, register `n` is `reg{n}`, an integer is written as
//! it stands in the Native operation, a name is the easy constant or record path `view.rs` prints.
//! Anything else (a text operand, a non-place destination, wrong arity, `neg|`/`this_or_next|`, an op
//! outside this family) is `None`: the kit form stays, and the share of `None`s is the measure.
//!
//! Deliberately unwritten, with the reason named instead of a spelling invented: `val_abs`,
//! `store_pow` and `store_sqrt` have no UW form today (no std helper, no operator) — see the lane
//! report's K-items. Literal scale in statement form is the remaining open point (K1): the plain
//! integer is the engine's raw value, while a bare UW local literal re-lowers ×1000, and a local's
//! role (game number vs id) is not knowable from the operation alone, so exact round-trip for
//! statement-form literals belongs to the "Native context" handling the ROADMAP already calls
//! for. (Kit-word `*_fixed_point` milli parameters are scaled in `view.rs` — K1 there is closed.)

use std::collections::{HashMap, HashSet};

use uw_atlas::Atlas;

use crate::lower::kit::kit_constant_names;
use crate::lower::singular;
use crate::{Arg, Op};

/// Every Native operation this lane reads. The integrator's coverage count and tests share this list.
pub const ARITH_OPS: &[&str] = &[
    "assign",
    "val_add",
    "val_sub",
    "val_mul",
    "val_div",
    "val_mod",
    "val_and",
    "val_or",
    "val_lshift",
    "val_rshift",
    "val_min",
    "val_max",
    "val_clamp",
    "store_add",
    "store_sub",
    "store_mul",
    "store_div",
    "store_mod",
    "store_and",
    "store_or",
    "store_random_in_range",
];

/// The arithmetic reader: the easy constant names, ready to write operands back.
pub struct F4Viewer {
    constants: HashMap<String, String>,
}

impl Default for F4Viewer {
    fn default() -> F4Viewer {
        F4Viewer::new()
    }
}

impl F4Viewer {
    pub fn new() -> F4Viewer {
        F4Viewer { constants: kit_constant_names() }
    }

    /// One assignment/arithmetic operation as a line of the language, or `None` when this family
    /// cannot write it (see the module table). Standalone, a declaring write (`assign`/`store_*`)
    /// to a local carries its own `let` — a bare `x = …` names no place outside a block that
    /// declared `x` (`Scope` still owns block rendering and suppresses the repeat `let`s there;
    /// a second `let` in one block is harmless: it re-assigns the same local).
    pub fn line(&self, atlas: &Atlas, op: &Op) -> Option<String> {
        let declares = matches!(
            op.name.as_str(),
            "assign"
                | "store_add"
                | "store_sub"
                | "store_mul"
                | "store_div"
                | "store_mod"
                | "store_and"
                | "store_or"
                | "store_random_in_range"
        );
        let local_dest = matches!(op.args.first(), Some(Arg::Local(_)));
        self.render(atlas, op, declares && local_dest)
    }

    fn render(&self, atlas: &Atlas, op: &Op, let_first: bool) -> Option<String> {
        if op.neg || op.this_or_next || !ARITH_OPS.contains(&op.name.as_str()) {
            return None;
        }
        let args = op.args.as_slice();
        let dest = |index: usize| -> Option<String> { self.place(&args[index]) };
        let value = |index: usize| -> Option<String> { self.operand(atlas, &args[index]) };
        let head = match op.name.as_str() {
            "assign" if args.len() == 2 => format!("{} = {}", dest(0)?, value(1)?),
            "val_add" if args.len() == 2 => format!("{} += {}", dest(0)?, value(1)?),
            "val_sub" if args.len() == 2 => format!("{} -= {}", dest(0)?, value(1)?),
            "val_mul" if args.len() == 2 => format!("{} *= {}", dest(0)?, value(1)?),
            "val_div" if args.len() == 2 => format!("{} /= {}", dest(0)?, value(1)?),
            "val_mod" if args.len() == 2 => format!("{} %= {}", dest(0)?, value(1)?),
            "val_and" if args.len() == 2 => {
                let d = dest(0)?;
                format!("{d} = {d} & {}", value(1)?)
            }
            "val_or" if args.len() == 2 => {
                let d = dest(0)?;
                format!("{d} = {d} | {}", value(1)?)
            }
            "val_lshift" if args.len() == 2 => {
                let d = dest(0)?;
                format!("{d} = {d} << {}", value(1)?)
            }
            "val_rshift" if args.len() == 2 => {
                let d = dest(0)?;
                format!("{d} = {d} >> {}", value(1)?)
            }
            "val_min" if args.len() == 2 => {
                let d = dest(0)?;
                format!("{d} = math.min({d}, {})", value(1)?)
            }
            "val_max" if args.len() == 2 => {
                let d = dest(0)?;
                format!("{d} = math.max({d}, {})", value(1)?)
            }
            "val_clamp" if args.len() == 3 => {
                let d = dest(0)?;
                format!("{d} = math.clamp({d}, {}, {})", value(1)?, value(2)?)
            }
            "store_add" if args.len() == 3 => format!("{} = {} + {}", dest(0)?, value(1)?, value(2)?),
            "store_sub" if args.len() == 3 => format!("{} = {} - {}", dest(0)?, value(1)?, value(2)?),
            "store_mul" if args.len() == 3 => format!("{} = {} * {}", dest(0)?, value(1)?, value(2)?),
            "store_div" if args.len() == 3 => format!("{} = {} / {}", dest(0)?, value(1)?, value(2)?),
            "store_mod" if args.len() == 3 => format!("{} = {} % {}", dest(0)?, value(1)?, value(2)?),
            "store_and" if args.len() == 3 => format!("{} = {} & {}", dest(0)?, value(1)?, value(2)?),
            "store_or" if args.len() == 3 => format!("{} = {} | {}", dest(0)?, value(1)?, value(2)?),
            "store_random_in_range" if args.len() == 3 => {
                format!("{} = math.random_in_range({}, {})", dest(0)?, value(1)?, value(2)?)
            }
            _ => return None,
        };
        Some(if let_first { format!("let {head}") } else { head })
    }

    /// A writable place: a local's bare name, `global.<name>`, or `reg<n>`. An integer, a kit name or
    /// a text is a value in Native, never a place the language can write, so it stays unwritten here.
    fn place(&self, arg: &Arg) -> Option<String> {
        match arg {
            Arg::Local(name) => {
                let name = name.trim_start_matches(':');
                ident(name).then(|| name.to_owned())
            }
            Arg::Global(name) => {
                let name = name.strip_prefix('$').unwrap_or(name.as_str());
                ident(name).then(|| format!("global.{name}"))
            }
            Arg::Reg(n) => Some(format!("reg{n}")),
            Arg::Int(_) | Arg::Name(_) | Arg::Text(_) | Arg::ScriptIndex(_) => None,
        }
    }

    /// A value operand, spelled as `view.rs` spells it plus the places above: a quick string stays
    /// unwritten (the text lane owns it), as in `Viewer::arg`.
    fn operand(&self, atlas: &Atlas, arg: &Arg) -> Option<String> {
        match arg {
            Arg::Name(name) => {
                if let Some(easy) = self.constants.get(name) {
                    if atlas.constant(name).is_some() {
                        return Some(easy.clone());
                    }
                }
                let (table, entry) = atlas.resolve_ref(name)?;
                let entry_name = entry.name.as_deref()?;
                if !entry_name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                    return None;
                }
                Some(format!("{}.{}", singular(table), entry_name.to_lowercase()))
            }
            Arg::Text(_) => None,
            _ => self.place(arg).or_else(|| match arg {
                Arg::Int(n) => Some(n.to_string()),
                _ => None,
            }),
        }
    }
}

/// Block state for the `let` spelling: the first write to a local in the block reads `let d = …`
/// (which is how UW declares it), later writes read `d = …`. A compound write (`val_*`) never takes
/// `let` — it reads a value the block already holds — but it does mark the local as present, so a
/// following plain write is `=`, not a second declaration. Globals and registers are never `let`.
#[derive(Default)]
pub struct Scope {
    declared: HashSet<String>,
}

impl Scope {
    pub fn new() -> Scope {
        Scope::default()
    }

    /// The line for `op` in this block, advancing the declared set on success.
    pub fn line(&mut self, viewer: &F4Viewer, atlas: &Atlas, op: &Op) -> Option<String> {
        let local = match op.args.first() {
            Some(Arg::Local(name)) => Some(name.trim_start_matches(':').to_owned()),
            _ => None,
        };
        let fresh = local.as_ref().is_some_and(|name| !self.declared.contains(name));
        let declares = matches!(op.name.as_str(), "assign" | "store_add" | "store_sub" | "store_mul" | "store_div" | "store_mod" | "store_and" | "store_or" | "store_random_in_range");
        let text = viewer.render(atlas, op, fresh && declares)?;
        if let Some(name) = local {
            self.declared.insert(name);
        }
        Some(text)
    }
}

fn ident(name: &str) -> bool {
    !name.is_empty()
        && name.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

#[cfg(test)]
mod tests {
    use super::*;
    use uw_atlas::Atlas;

    /// A minimal atlas: the arithmetic ops as LHS ops, one easy constant, one party and one troop.
    fn atlas() -> Atlas {
        let mut ops = Vec::new();
        for (i, name) in ARITH_OPS.iter().enumerate() {
            ops.push(format!(
                r#"{{"name": "{name}", "code": {}, "line": null, "signature": "", "lhs": true, "can_fail": false, "global_lhs": true}}"#,
                i + 1
            ));
        }
        let json = format!(
            r#"{{"schema": 1, "ops": [{}],
                "hooks": [], "ranges": [],
                "constants": [{{"name": "ca_strength", "value": 0, "module": "m.py", "line": null}}],
                "globals": ["g_x"],
                "tables": {{
                  "parties": {{"module": "m.py", "var": "parties", "id_file": null, "id_prefix": "p", "ref_tag": "p",
                    "entries": [{{"index": 1, "name": "town_6", "id": "p_town_6", "dup": null, "line": null, "value": "p_town_6"}}]}},
                  "troops": {{"module": "m.py", "var": "troops", "id_file": null, "id_prefix": "trp", "ref_tag": "trp",
                    "entries": [{{"index": 0, "name": "player", "id": "trp_player", "dup": null, "line": null, "value": "trp_player"}}]}}
                }}}}"#,
            ops.join(",")
        );
        Atlas::from_str(&json).expect("the inline atlas is valid")
    }

    fn op(name: &str, args: Vec<Arg>) -> Op {
        Op { name: name.to_owned(), args, neg: false, this_or_next: false }
    }
    fn local(s: &str) -> Arg {
        Arg::Local(format!(":{s}"))
    }
    fn global(s: &str) -> Arg {
        Arg::Global(format!("${s}"))
    }
    fn named(s: &str) -> Arg {
        Arg::Name(s.to_owned())
    }

    /// (operation, expected line): every row of the module table, golden. A declaring write
    /// (`assign`/`store_*`) to a local carries its `let` standalone; a compound `val_*` write
    /// never does (it reads a value the block already holds).
    fn golden() -> Vec<(Op, &'static str)> {
        vec![
            (op("assign", vec![local("x"), Arg::Int(5)]), "let x = 5"),
            (op("assign", vec![global("g_x"), local("y")]), "global.g_x = y"),
            (op("assign", vec![Arg::Reg(0), Arg::Int(1)]), "reg0 = 1"),
            (op("val_add", vec![local("x"), Arg::Int(5)]), "x += 5"),
            (op("val_sub", vec![local("x"), local("y")]), "x -= y"),
            (op("val_mul", vec![local("x"), Arg::Int(1000)]), "x *= 1000"),
            (op("val_div", vec![local("x"), Arg::Int(2)]), "x /= 2"),
            (op("val_mod", vec![local("x"), Arg::Int(3)]), "x %= 3"),
            (op("val_and", vec![local("flags"), Arg::Int(4)]), "flags = flags & 4"),
            (op("val_or", vec![local("flags"), Arg::Int(1)]), "flags = flags | 1"),
            (op("val_lshift", vec![local("x"), Arg::Int(2)]), "x = x << 2"),
            (op("val_rshift", vec![local("x"), Arg::Int(2)]), "x = x >> 2"),
            (op("val_min", vec![local("x"), Arg::Int(10)]), "x = math.min(x, 10)"),
            (op("val_max", vec![local("x"), Arg::Int(10)]), "x = math.max(x, 10)"),
            (op("val_clamp", vec![local("x"), Arg::Int(0), Arg::Int(100)]), "x = math.clamp(x, 0, 100)"),
            (op("store_add", vec![local("x"), local("a"), local("b")]), "let x = a + b"),
            (op("store_sub", vec![local("x"), local("a"), Arg::Int(1)]), "let x = a - 1"),
            (op("store_mul", vec![local("x"), local("a"), Arg::Int(3)]), "let x = a * 3"),
            (op("store_div", vec![local("x"), local("a"), Arg::Int(2)]), "let x = a / 2"),
            (op("store_mod", vec![local("x"), local("a"), Arg::Int(7)]), "let x = a % 7"),
            (op("store_and", vec![local("x"), local("a"), local("b")]), "let x = a & b"),
            (op("store_or", vec![local("x"), local("a"), local("b")]), "let x = a | b"),
            (op("store_random_in_range", vec![local("r"), Arg::Int(1), Arg::Int(10)]), "let r = math.random_in_range(1, 10)"),
            // no fusion: a store whose destination is an operand stays the binary form
            (op("store_add", vec![local("x"), local("x"), Arg::Int(5)]), "let x = x + 5"),
            // name operands read as the easy constant / record path, like `Viewer::line`
            (op("assign", vec![local("s"), named("ca_strength")]), "let s = ca.strength"),
            (op("val_add", vec![local("x"), named("p_town_6")]), "x += party.town_6"),
        ]
    }

    #[test]
    fn every_row_of_the_table_reads_as_its_golden_line() {
        let viewer = F4Viewer::new();
        let atlas = atlas();
        for (native, want) in golden() {
            assert_eq!(viewer.line(&atlas, &native).as_deref(), Some(want), "{native:?}");
        }
    }

    #[test]
    fn every_golden_line_parses_as_a_statement() {
        for (_, line) in golden() {
            let src = format!("fn f() {{\n{line}\n}}\n");
            crate::parse("t", "features/t.uw", &src)
                .unwrap_or_else(|errors| panic!("{line:?} must parse: {errors:?}"));
        }
    }

    #[test]
    fn what_this_lane_cannot_write_stays_unwritten() {
        let viewer = F4Viewer::new();
        let atlas = atlas();
        let mut negated = op("val_add", vec![local("x"), Arg::Int(1)]);
        negated.neg = true;
        let mut chained = op("assign", vec![local("x"), Arg::Int(1)]);
        chained.this_or_next = true;
        for native in [
            negated,
            chained,
            op("val_add", vec![local("x")]),                                  // wrong arity
            op("store_add", vec![local("x"), local("y")]),                    // wrong arity
            op("assign", vec![Arg::Int(1), Arg::Int(2)]),                     // not a place
            op("assign", vec![named("trp_player"), Arg::Int(1)]),             // a value, not a place
            op("assign", vec![local("x"), Arg::Text("@hi".into())]),          // text lane
            op("val_abs", vec![local("x")]),                                  // no UW form (K2)
            op("store_pow", vec![local("x"), local("a"), Arg::Int(2)]),       // no UW form (K2)
            op("store_sqrt", vec![local("x"), local("a")]),                   // no UW form (K2)
            op("jump_to_menu", vec![named("mnu_camp")]),                      // not this family
            op("assign", vec![Arg::Local(":1bad".into()), Arg::Int(1)]),      // not an identifier
        ] {
            assert_eq!(viewer.line(&atlas, &native), None, "{native:?}");
        }
    }

    #[test]
    fn scope_reads_the_first_local_write_as_let_and_later_writes_plain() {
        let viewer = F4Viewer::new();
        let atlas = atlas();
        let mut scope = Scope::new();
        let line = |scope: &mut Scope, native: &Op| scope.line(&viewer, &atlas, native);
        assert_eq!(
            line(&mut scope, &op("assign", vec![local("x"), Arg::Int(5)])).as_deref(),
            Some("let x = 5")
        );
        assert_eq!(
            line(&mut scope, &op("val_add", vec![local("x"), Arg::Int(1)])).as_deref(),
            Some("x += 1")
        );
        assert_eq!(
            line(&mut scope, &op("store_add", vec![local("x"), local("x"), Arg::Int(1)])).as_deref(),
            Some("x = x + 1")
        );
        // a compound write on a fresh local is read as-is, and counts as present afterwards
        assert_eq!(
            line(&mut scope, &op("val_add", vec![local("y"), Arg::Int(1)])).as_deref(),
            Some("y += 1")
        );
        assert_eq!(
            line(&mut scope, &op("assign", vec![local("y"), Arg::Int(2)])).as_deref(),
            Some("y = 2")
        );
        // globals and registers are never declared with `let`
        assert_eq!(
            line(&mut scope, &op("assign", vec![global("g_x"), Arg::Int(1)])).as_deref(),
            Some("global.g_x = 1")
        );
        assert_eq!(
            line(&mut scope, &op("store_random_in_range", vec![local("r"), Arg::Int(1), Arg::Int(9)])).as_deref(),
            Some("let r = math.random_in_range(1, 9)")
        );
    }
}

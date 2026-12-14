//! `attempt { … } else attempt { … } else { … }` and `require <cond>` lowering (SAL-B12, G3a).
//!
//! The `require` decision (made here, with the evidence): **`Stmt::Require` comes into the core
//! together with `Stmt::Attempt`** — the old front's pair (§4.2/§4.3, `uw_syntax` doc comments:
//! "the first arm whose `require`s all hold runs").
//!
//! - Without a condition-bearing statement an attempt arm is unconditional, so the first arm
//!   would always win and every later arm would be dead code: `Attempt` alone is a trap, not a
//!   language feature.
//! - The core `if` chain can only spell an arm whose guard is its *first* statement, evaluated
//!   before the arm runs. A `require` in the middle of an arm — after statements that must run
//!   first — and a standalone `require` guarding the rest of a block change meaning if they are
//!   desugared to nested `if`s (the inventory's `attempt/require` → `if` arrow in ROADMAP E14(4)
//!   would move the condition's evaluation before those statements).
//! - The lowering is the old pipeline's, unchanged (`uw_lower::Stmt::Require`/`Stmt::Attempt`):
//!   `require` writes its condition exactly as an `if` head does ([`Ctx::cond`]), and `attempt`
//!   brackets plain arm blocks with `try_begin` / `else_try` / `try_end`. A failing operation in
//!   an arm — in practice the `require` — falls through to the next arm, which is the Native
//!   semantics the form exists for. No `guarded_body` wrap (that is `if`'s job: there, a failing
//!   operation inside the `then` body must *not* fall into the `else`).
//!
//! Known boundary (K-item): a `wait` inside an attempt arm is not flow-cut (the flow planner
//! does not descend into arms), so it fails at lowering with the "`wait` belongs in a function's
//! own steps" error rather than running as a flow step.

use super::*;

impl Ctx<'_> {
    /// `attempt { … } else attempt { … } …`: `try_begin`, arm 1, `else_try`, arm 2, …, `try_end`
    /// (the old `uw_lower` shape, §4.3). Each arm is a plain block in its own scope.
    pub(super) fn attempt_stmt(&mut self, arms: &[Block], span: Span) -> Result<(), Error> {
        self.emit("try_begin", Vec::new(), span)?;
        for (index, arm) in arms.iter().enumerate() {
            if index > 0 {
                self.emit("else_try", Vec::new(), span)?;
            }
            self.block(arm)?;
        }
        self.emit("try_end", Vec::new(), span)
    }

    /// `require <cond>`: the condition's operations inline, exactly as an `if` head writes them —
    /// they hold, or the enclosing block/arm ends here.
    pub(super) fn require_stmt(&mut self, cond: &Expr) -> Result<(), Error> {
        self.cond(cond)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::Stmt;

    fn attempt_atlas() -> Atlas {
        let op = |name: &str, code: u32, lhs: bool, can_fail: bool| {
            format!(
                r#"{{"name": "{name}", "code": {code}, "line": null, "signature": "", "lhs": {lhs}, "can_fail": {can_fail}, "global_lhs": {lhs}}}"#
            )
        };
        let ops = [
            op("assign", 1, true, false),
            op("store_script_param", 2, true, false),
            op("str_store_string", 3, true, false),
            op("gt", 4, false, true),
            op("ge", 5, false, true),
            op("eq", 6, false, true),
            op("try_begin", 7, false, false),
            op("else_try", 8, false, false),
            op("try_end", 9, false, false),
            op("display_message", 10, false, false),
        ];
        Atlas::from_str(&format!(
            r#"{{"schema": 1, "ops": [{}], "hooks": ["game_start"], "ranges": [], "constants": [], "globals": [], "tables": {{}}}}"#,
            ops.join(",")
        ))
        .expect("the attempt test atlas is valid")
    }

    fn probe_file(source: &str) -> crate::ast::File {
        crate::parse("attempt_probe", "features/attempt_probe.uw", source)
            .unwrap_or_else(|errors| panic!("does not parse: {errors:?}"))
    }

    #[test]
    fn attempt_chain_and_require_parse() {
        let file = probe_file(
            "fn probe(n: number) {\n    attempt {\n        require n > 10\n        n = 1\n    } else attempt {\n        require n == 10\n    } else {\n        n = 3\n    }\n}\n",
        );
        let crate::ast::Item::Fn { body, .. } = &file.items[0] else { panic!("the probe fn") };
        let Stmt::Attempt { arms, .. } = &body[0] else { panic!("attempt stmt: {:?}", body[0]) };
        assert_eq!(arms.len(), 3, "two attempt arms plus the plain else");
        assert!(matches!(&arms[0][0], Stmt::Require { .. }), "arm 1 starts with its require");
        assert!(matches!(&arms[1][0], Stmt::Require { .. }), "arm 2 starts with its require");
    }

    #[test]
    fn a_variable_named_attempt_or_require_still_parses() {
        let file = probe_file("fn probe() {\n    let attempt = 3\n    attempt = 4\n    let require = 1\n}\n");
        let crate::ast::Item::Fn { body, .. } = &file.items[0] else { panic!("the probe fn") };
        assert!(matches!(&body[1], Stmt::Assign { .. }), "attempt = 4 stays an assignment: {:?}", body[1]);
    }

    #[test]
    fn else_if_after_attempt_is_refused_with_the_fix() {
        let errors = crate::parse(
            "attempt_probe",
            "features/attempt_probe.uw",
            "fn probe(n: number) {\n    attempt {\n        n = 1\n    } else if n > 1 {\n        n = 2\n    }\n}\n",
        )
        .expect_err("else if after attempt must not parse");
        let text: Vec<String> = errors.iter().map(|e| e.message.clone()).collect();
        assert!(
            text.iter().any(|m| m.contains("`else if` cannot follow an `attempt` block")),
            "{text:?}"
        );
        assert!(text.iter().any(|m| m.contains("else attempt")), "{text:?}");
    }

    #[test]
    fn check_walks_attempt_arms_and_require_conditions() {
        // `require` with text is a type mismatch — and it sits in the *second* arm, so the
        // diagnostic proves the arms (and the require condition) are walked.
        let file = probe_file(
            "fn probe(n: number) {\n    attempt {\n        require n > 1\n    } else attempt {\n        require \"text\"\n    }\n}\n",
        );
        let report = crate::check::check_file(&file);
        assert_eq!(report.mismatches().count(), 1, "{:?}", report.diagnostics);
    }

    #[test]
    fn attempt_lowers_to_try_arms_and_require_is_inline() {
        let file = probe_file(
            "fn probe(n: number) {\n    attempt {\n        require n > 10\n        n = 1\n    } else attempt {\n        require n == 10\n        n = 2\n    } else {\n        n = 3\n    }\n    require n >= 0\n    n = 4\n}\n",
        );
        let data = CoreData::builtin().expect("the committed properties.toml is valid");
        let lowered = crate::lower::lower(&[file], &attempt_atlas(), &data)
            .unwrap_or_else(|errors| panic!("lowering failed: {errors:?}"));
        let (_, ops) = lowered
            .scripts
            .iter()
            .find(|(name, _)| name.ends_with("probe"))
            .expect("the probe script");
        let names: Vec<&str> = ops.iter().map(|op| op.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "store_script_param",
                "try_begin",
                "gt",
                "assign",
                "else_try",
                "eq",
                "assign",
                "else_try",
                "assign",
                "try_end",
                "ge",
                "assign",
            ],
            "{names:?}"
        );
    }
}

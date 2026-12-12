//! `uw build --debug counters` (SAL-C08 / H6): a measured hot-path counter/cost report
//! for the build pipeline. Deliberately NOT wired in this lane — the integrator wire
//! points are listed at the bottom of this header.
//!
//! Measured, not decorative — every number in a snapshot comes from exactly one of:
//! 1. wall time around a real closure (`Counters::measure`, `global_measure`,
//!    `PhaseTimer`), taken with `std::time::Instant` at the call site;
//! 2. work units counted from the real input by the measuring helper itself
//!    (`measure_parse` uses `text.len()` and runs the real `uw_syntax::parse`;
//!    `record_kit_report` uses `report.outputs.len()`);
//! 3. a `uw_kitrun::Report`, whose `total_seconds`/step times the kit runner already
//!    measured with its own `Instant` (`uw_kitrun` `build`: `t0.elapsed()` per step
//!    and for the total) — copied here, never re-estimated.
//! A `record(...)` with a hand-made `Duration` is only the primitive the three paths
//! above funnel into; the tests feed it explicit durations solely to pin the sorting
//! and formatting, and separately prove paths 1–3 against real parser/kit data.
//!
//! Phases are the named hot steps of the two build routes, in pipeline order:
//! `atlas_load` (`setup::ensure_atlas`/`Atlas::from_path`), `parse`
//! (`uw_syntax::parse` per source), `check` (legacy `uw_check::check_with_schemas`;
//! core checker inside the gated lowering), `lower` (core `lower_project_gated`),
//! `emit` (`uw_emit::emit` + overlay writes in `build::build_checked_with`), `kit`
//! (`uw_kitrun::build`, the ~30 s step), `install` (`build::install`).
//!
//! Integrator wiring (minimal, deliberately not done here):
//! ```text
//! // main.rs, module list (allow until the measure sites below are wrapped):
//! mod debug_counters;
//!
//! // main.rs, main(): strip the flag BEFORE dispatch, so `counters` is never
//! // mistaken for the mod folder by `build_folder_index`, and the plain `--debug`
//! // the existing parsers look for is preserved:
//! let (args, counters) = match debug_counters::take_counters_flag(&args) {
//!     Ok(pair) => pair,
//!     Err(message) => return fail(&message),
//! };
//! if counters { debug_counters::begin(); }
//! let code = match args.first()... { /* existing dispatch, unchanged */ };
//! if counters { debug_counters::print_report(has_json_flag(&args)); }
//! code
//! // `--json` builds get one NDJSON `{"event":"counters",...}` line on stdout;
//! // human builds get the text report on stderr (stdout stays clean).
//!
//! // Measure sites (each is one wrapper around the existing call, result unchanged):
//! //   core_build::run / build::run   atlas load, `lower_project_gated`, lock writes
//! //   build::parse_sources_collect   per-file `uw_syntax::parse`  (or measure_parse)
//! //   build::build_checked_with      `uw_emit::emit`, `uw_kitrun::build` (then
//! //                                  `global_record_kit_report(&report)`), `install`
//! // Long scopes that span early returns use `PhaseTimer::start(..)` (records on
//! // drop, including the error/panic path).
//! ```
//!
//! Deferred (K-items for the integrator): whole-table `uw build-project` already
//! works through the `main()` strip above, but its `load_records`/emit sites have no
//! phase wrappers yet; the legacy checker's re-read inside `build_checked_with`
//! double-counts `parse`/`check` until that re-read is threaded or dropped; no
//! per-file or per-table breakdown (totals only, so the report stays pasteable —
//! no paths, no timestamps).

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fmt;
use std::time::{Duration, Instant};

/// One named hot step of the build pipeline. Names are the stable wire spelling
/// used in the text report and the `--json` event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Phase {
    AtlasLoad,
    Parse,
    Check,
    Lower,
    Emit,
    Kit,
    Install,
}

impl Phase {
    #[cfg(test)]
    pub const ALL: [Phase; 7] = [
        Phase::AtlasLoad,
        Phase::Parse,
        Phase::Check,
        Phase::Lower,
        Phase::Emit,
        Phase::Kit,
        Phase::Install,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Phase::AtlasLoad => "atlas_load",
            Phase::Parse => "parse",
            Phase::Check => "check",
            Phase::Lower => "lower",
            Phase::Emit => "emit",
            Phase::Kit => "kit",
            Phase::Install => "install",
        }
    }

    #[cfg(test)]
    pub fn from_name(name: &str) -> Option<Phase> {
        Phase::ALL.into_iter().find(|phase| phase.name() == name)
    }
}

impl fmt::Display for Phase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// What was measured for one phase: how often it ran, total/max wall time, and the
/// work units counted from its real input (bytes parsed, output files, ...).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PhaseStats {
    pub calls: u64,
    pub total_ns: u64,
    pub max_ns: u64,
    pub units: u64,
}

impl PhaseStats {
    /// Mean nanoseconds per work unit, or `None` when no units were counted —
    /// never a fabricated 0.
    pub fn ns_per_unit(&self) -> Option<f64> {
        if self.units == 0 {
            None
        } else {
            Some(self.total_ns as f64 / self.units as f64)
        }
    }
}

/// The accumulator. `Counters::new(true)` measures; a disabled one runs every
/// closure unchanged and records nothing (the no-flag build pays no timing).
#[derive(Debug, Clone, Default)]
pub struct Counters {
    enabled: bool,
    phases: BTreeMap<Phase, PhaseStats>,
}

impl Counters {
    pub fn new(enabled: bool) -> Self {
        Counters {
            enabled,
            phases: BTreeMap::new(),
        }
    }

    pub fn enabled(&self) -> bool {
        self.enabled
    }

    /// The primitive every measured path funnels into.
    pub fn record(&mut self, phase: Phase, elapsed: Duration, units: u64) {
        if !self.enabled {
            return;
        }
        let entry = self.phases.entry(phase).or_default();
        let ns = elapsed.as_nanos().min(u64::MAX as u128) as u64;
        entry.calls += 1;
        entry.total_ns = entry.total_ns.saturating_add(ns);
        entry.max_ns = entry.max_ns.max(ns);
        entry.units = entry.units.saturating_add(units);
    }

    /// Count work units whose time is already accounted by a surrounding
    /// measurement (e.g. files emitted inside the timed `emit` scope).
    pub fn add_units(&mut self, phase: Phase, units: u64) {
        if !self.enabled {
            return;
        }
        let entry = self.phases.entry(phase).or_default();
        entry.units = entry.units.saturating_add(units);
    }

    /// Runs `f`, recording its real wall time and `units` (counted by the caller
    /// from its real input) under `phase`. When disabled, `f` just runs.
    #[cfg(test)]
    pub fn measure<T>(&mut self, phase: Phase, units: u64, f: impl FnOnce() -> T) -> T {
        if !self.enabled {
            return f();
        }
        let start = Instant::now();
        let value = f();
        self.record(phase, start.elapsed(), units);
        value
    }

    /// Parses one UW source with the real parser, timed, with its byte length as
    /// the work units. A parse error still records the call and its time.
    #[cfg(test)]
    pub fn measure_parse(&mut self, text: &str) -> Result<uw_syntax::File, uw_diag::Diagnostic> {
        let units = text.len() as u64;
        self.measure(Phase::Parse, units, || uw_syntax::parse(text))
    }

    /// Copies the kit runner's own measured total into the `kit` phase; the work
    /// units are the real output count. A non-finite or negative total (a report
    /// this build did not produce) records the call with 0 ns rather than an
    /// invented duration.
    pub fn record_kit_report(&mut self, report: &uw_kitrun::Report) {
        let ns = if report.total_seconds.is_finite() && report.total_seconds > 0.0 {
            (report.total_seconds * 1_000_000_000.0) as u64
        } else {
            0
        };
        self.record(
            Phase::Kit,
            Duration::from_nanos(ns),
            report.outputs.len() as u64,
        );
    }

    #[cfg(test)]
    pub fn stats(&self, phase: Phase) -> PhaseStats {
        self.phases.get(&phase).copied().unwrap_or_default()
    }

    pub fn snapshot(&self) -> Snapshot {
        let mut rows: Vec<PhaseRow> = self
            .phases
            .iter()
            .filter(|(_, stats)| stats.calls > 0 || stats.units > 0)
            .map(|(&phase, &stats)| PhaseRow { phase, stats })
            .collect();
        // Most expensive first; the name breaks ties so output is deterministic.
        rows.sort_by(|a, b| {
            b.stats
                .total_ns
                .cmp(&a.stats.total_ns)
                .then_with(|| a.phase.name().cmp(b.phase.name()))
        });
        let mut snapshot = Snapshot {
            rows,
            total_calls: 0,
            total_ns: 0,
            total_units: 0,
        };
        for row in &snapshot.rows {
            snapshot.total_calls += row.stats.calls;
            snapshot.total_ns += row.stats.total_ns;
            snapshot.total_units += row.stats.units;
        }
        snapshot
    }

    #[cfg(test)]
    pub fn render(&self) -> String {
        self.snapshot().render()
    }

    #[cfg(test)]
    pub fn to_json(&self) -> serde_json::Value {
        self.snapshot().to_json()
    }
}

/// One phase's row in a snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhaseRow {
    pub phase: Phase,
    pub stats: PhaseStats,
}

/// An immutable, deterministically ordered view of a [`Counters`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    pub rows: Vec<PhaseRow>,
    pub total_calls: u64,
    pub total_ns: u64,
    pub total_units: u64,
}

impl Snapshot {
    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    #[cfg(test)]
    pub fn row(&self, phase: Phase) -> Option<PhaseRow> {
        self.rows.iter().copied().find(|row| row.phase == phase)
    }

    pub fn render(&self) -> String {
        let mut out = String::from("debug counters (measured):\n");
        if self.rows.is_empty() {
            out.push_str("  (no phases recorded)\n");
            return out;
        }
        for row in &self.rows {
            let stats = &row.stats;
            let per_unit = match stats.ns_per_unit() {
                Some(value) => format!("{value:.1}"),
                None => "-".to_owned(),
            };
            out.push_str(&format!(
                "  {:<12} calls={} total={:.3}ms max={:.3}ms units={} ns/unit={}\n",
                row.phase.name(),
                stats.calls,
                stats.total_ns as f64 / 1_000_000.0,
                stats.max_ns as f64 / 1_000_000.0,
                stats.units,
                per_unit,
            ));
        }
        out.push_str(&format!(
            "  {:<12} calls={} total={:.3}ms units={}\n",
            "total",
            self.total_calls,
            self.total_ns as f64 / 1_000_000.0,
            self.total_units,
        ));
        out
    }

    /// The `--json` shape: one `counters` event object (integrator emits it as a
    /// single NDJSON line). `ns_per_unit` is `null` when a phase counted no units.
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "event": "counters",
            "phases": self.rows.iter().map(|row| serde_json::json!({
                "phase": row.phase.name(),
                "calls": row.stats.calls,
                "total_ns": row.stats.total_ns,
                "max_ns": row.stats.max_ns,
                "units": row.stats.units,
                "ns_per_unit": row.stats.ns_per_unit(),
            })).collect::<Vec<_>>(),
            "total": {
                "calls": self.total_calls,
                "total_ns": self.total_ns,
                "units": self.total_units,
            },
        })
    }
}

// ---------------------------------------------------------------------------
// Whole-process recorder (what the integrator wires). A CLI run is one build on
// one thread (the same assumption `build::json_begin` makes for its counters);
// thread-local storage keeps the tests below parallel-safe.

thread_local! {
    static GLOBAL: RefCell<Option<Counters>> = RefCell::new(None);
}

/// Starts (or restarts, discarding the previous run) measured recording on this
/// thread. Call once, before dispatch, only when `--debug counters` was given.
pub fn begin() {
    GLOBAL.with(|global| *global.borrow_mut() = Some(Counters::new(true)));
}

/// Stops recording and returns the snapshot; `None` when never begun (or already
/// ended). After `end`, `is_enabled` is false again.
pub fn end() -> Option<Snapshot> {
    GLOBAL.with(|global| {
        global
            .borrow_mut()
            .take()
            .map(|counters| counters.snapshot())
    })
}

pub fn is_enabled() -> bool {
    GLOBAL.with(|global| global.borrow().as_ref().is_some_and(Counters::enabled))
}

pub fn global_record(phase: Phase, elapsed: Duration, units: u64) {
    GLOBAL.with(|global| {
        if let Some(counters) = global.borrow_mut().as_mut() {
            counters.record(phase, elapsed, units);
        }
    });
}

pub fn global_add_units(phase: Phase, units: u64) {
    GLOBAL.with(|global| {
        if let Some(counters) = global.borrow_mut().as_mut() {
            counters.add_units(phase, units);
        }
    });
}

/// Records a kit report produced by the current build into the current run.
pub fn global_record_kit_report(report: &uw_kitrun::Report) {
    GLOBAL.with(|global| {
        if let Some(counters) = global.borrow_mut().as_mut() {
            counters.record_kit_report(report);
        }
    });
}

/// `Counters::measure` against the whole-process run; runs `f` untouched when
/// recording was never begun.
pub fn global_measure<T>(phase: Phase, units: u64, f: impl FnOnce() -> T) -> T {
    // No borrow is held across `f`, so nested measurements record normally.
    // A panicking `f` is not recorded here; long scopes that must record on the
    // failure path use `PhaseTimer` instead.
    if !is_enabled() {
        return f();
    }
    let start = Instant::now();
    let value = f();
    global_record(phase, start.elapsed(), units);
    value
}

/// RAII timer for scopes that span early returns: created with
/// `PhaseTimer::start(phase, units)`, records the real elapsed wall time on
/// drop — including when the scope exits by `?`, return, or panic. When
/// recording was never begun it holds no `Instant` and records nothing.
pub struct PhaseTimer {
    phase: Phase,
    units: u64,
    start: Option<Instant>,
}

impl PhaseTimer {
    pub fn start(phase: Phase, units: u64) -> PhaseTimer {
        PhaseTimer {
            phase,
            units,
            start: is_enabled().then(Instant::now),
        }
    }
}

impl Drop for PhaseTimer {
    fn drop(&mut self) {
        if let Some(start) = self.start {
            global_record(self.phase, start.elapsed(), self.units);
        }
    }
}

#[cfg(test)]
pub fn snapshot_global() -> Option<Snapshot> {
    GLOBAL.with(|global| global.borrow().as_ref().map(Counters::snapshot))
}

/// Ends the run and prints its report: one NDJSON `counters` line on stdout for
/// `--json` builds, the text report on stderr otherwise. Returns whether a run
/// was active (and therefore printed).
pub fn print_report(json: bool) -> bool {
    let Some(snapshot) = end() else {
        return false;
    };
    if json {
        println!("{}", snapshot.to_json());
    } else {
        eprint!("{}", snapshot.render());
    }
    true
}

/// Splits the counters request out of a `uw build` argument list:
/// `--debug counters`, `--debug=counters` and `--debug-counters` all select it.
/// The pair form is rewritten to a bare `--debug`, so the existing parsers still
/// see plain debug and the word `counters` is never taken as the mod folder.
/// A bare `counters` (a folder so named) and a bare `--debug` pass through
/// untouched; an unknown `--debug=<mode>` is an error, never silently plain.
pub fn take_counters_flag(args: &[String]) -> Result<(Vec<String>, bool), String> {
    let mut kept: Vec<String> = Vec::with_capacity(args.len());
    let mut counters = false;
    let mut it = args.iter().peekable();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--debug-counters" | "--debug=counters" => counters = true,
            "--debug" if it.peek().is_some_and(|next| next.as_str() == "counters") => {
                it.next();
                counters = true;
                kept.push("--debug".to_owned());
            }
            flag if flag.starts_with("--debug=") => {
                return Err(format!(
                    "unknown --debug mode '{}' (expected `--debug`, `--debug counters`, `--debug=counters` or `--debug-counters`)",
                    flag.trim_start_matches("--debug=")
                ));
            }
            _ => kept.push(arg.clone()),
        }
    }
    Ok((kept, counters))
}

/// True when `args` selects the counters report (see [`take_counters_flag`]);
/// an unknown `--debug=<mode>` counts as false here — the error path belongs to
/// `take_counters_flag` at the wire point.
#[cfg(test)]
pub fn has_counters_flag(args: &[String]) -> bool {
    take_counters_flag(args).is_ok_and(|(_, counters)| counters)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::collections::BTreeMap;

    /// A real source the parser accepts, larger than a one-liner so its parse
    /// time is genuinely measurable.
    fn real_source() -> String {
        let mut text = String::from("on game.start {\n    display.message(\"hi\")\n}\n");
        for i in 0..40 {
            text.push_str(&format!(
                "on game.start {{\n    display.message(\"m{i}\")\n}}\n"
            ));
        }
        text
    }

    fn kit_report(total_seconds: f64, outputs: usize) -> uw_kitrun::Report {
        let mut outputs_map = BTreeMap::new();
        for i in 0..outputs {
            outputs_map.insert(
                format!("module_scripts_{i}.txt"),
                uw_kitrun::OutputFile {
                    bytes: 100 + i as u64,
                    sha256: format!("{i:064x}"),
                },
            );
        }
        uw_kitrun::Report {
            kit_hash: "fixture".to_owned(),
            no_ids: false,
            overlay: None,
            steps: vec![uw_kitrun::StepResult {
                step: "process_scripts".to_owned(),
                exit: 0,
                seconds: total_seconds,
                stdout: String::new(),
                stderr: String::new(),
                problems: Vec::new(),
            }],
            failed_steps: Vec::new(),
            total_seconds,
            outputs: outputs_map,
        }
    }

    #[test]
    fn measure_parse_counts_calls_bytes_and_real_parse_time() {
        let mut counters = Counters::new(true);
        let first = real_source();
        let second = String::from("on game.start {\n}\n");
        let broken = String::from("on game.start {\n");

        let parsed = counters.measure_parse(&first).unwrap();
        assert!(
            !parsed.items.is_empty(),
            "the real parser accepted the fixture source"
        );
        counters.measure_parse(&second).unwrap();
        // A failed parse is still measured work (the build stops on it).
        assert!(
            counters.measure_parse(&broken).is_err(),
            "unclosed block must not parse"
        );

        let stats = counters.stats(Phase::Parse);
        assert_eq!(stats.calls, 3);
        assert_eq!(
            stats.units,
            (first.len() + second.len() + broken.len()) as u64,
            "units are the real byte lengths fed to the parser"
        );
        assert!(
            stats.total_ns > 0,
            "parsing 41 real sources took measurable time"
        );
        assert!(stats.max_ns > 0 && stats.max_ns <= stats.total_ns);
    }

    #[test]
    fn disabled_counters_run_the_work_and_record_nothing() {
        let mut counters = Counters::new(false);
        let ran = Cell::new(0u64);
        let value = counters.measure(Phase::Kit, 7, || {
            ran.set(ran.get() + 1);
            42
        });
        assert_eq!(value, 42);
        assert_eq!(
            ran.get(),
            1,
            "the closure ran exactly once, measurer or not"
        );
        let parsed = counters.measure_parse(&real_source()).unwrap();
        assert!(!parsed.items.is_empty());
        counters.record(Phase::Kit, Duration::from_secs(5), 3);
        counters.record_kit_report(&kit_report(1.25, 3));
        let snapshot = counters.snapshot();
        assert!(snapshot.is_empty());
        assert!(snapshot.render().contains("(no phases recorded)"));
        assert_eq!(snapshot.to_json()["phases"], serde_json::json!([]));
    }

    #[test]
    fn record_kit_report_copies_the_kit_runners_measured_seconds() {
        let mut counters = Counters::new(true);
        counters.record_kit_report(&kit_report(1.25, 3));
        let stats = counters.stats(Phase::Kit);
        assert_eq!(stats.calls, 1);
        assert_eq!(
            stats.total_ns, 1_250_000_000,
            "1.25 s as measured by uw_kitrun"
        );
        assert_eq!(stats.max_ns, 1_250_000_000);
        assert_eq!(stats.units, 3, "the report's real output count");

        let mut unknown = Counters::new(true);
        unknown.record_kit_report(&kit_report(f64::NAN, 0));
        let stats = unknown.stats(Phase::Kit);
        assert_eq!(
            (stats.calls, stats.total_ns, stats.units),
            (1, 0, 0),
            "a non-finite total records the call with 0 ns, no invented duration"
        );
    }

    #[test]
    fn snapshot_sorts_by_cost_and_renders_units_json() {
        // Explicit durations: this pins sorting/formatting only — the measured
        // paths above are proven by the parser/kit tests.
        let mut counters = Counters::new(true);
        counters.record(Phase::Parse, Duration::from_nanos(4_000), 4);
        counters.record(Phase::Parse, Duration::from_nanos(2_000), 4);
        counters.record(Phase::Kit, Duration::from_nanos(1_250_000_000), 3);
        counters.record(Phase::Check, Duration::from_nanos(500), 0);

        let snapshot = counters.snapshot();
        let order: Vec<Phase> = snapshot.rows.iter().map(|row| row.phase).collect();
        assert_eq!(order, [Phase::Kit, Phase::Parse, Phase::Check]);
        assert_eq!(
            (
                snapshot.total_calls,
                snapshot.total_ns,
                snapshot.total_units
            ),
            (4, 1_250_006_500, 11)
        );

        let parse = snapshot.row(Phase::Parse).unwrap();
        assert_eq!(
            (parse.stats.calls, parse.stats.max_ns, parse.stats.units),
            (2, 4_000, 8)
        );
        assert_eq!(parse.stats.ns_per_unit(), Some(750.0));
        assert_eq!(
            snapshot.row(Phase::Check).unwrap().stats.ns_per_unit(),
            None
        );

        let text = snapshot.render();
        assert!(text.contains("debug counters (measured):"), "{text}");
        assert!(
            text.contains(
                "kit          calls=1 total=1250.000ms max=1250.000ms units=3 ns/unit=416666666.7"
            ),
            "{text}"
        );
        assert!(
            text.contains("parse        calls=2 total=0.006ms max=0.004ms units=8 ns/unit=750.0"),
            "{text}"
        );
        assert!(
            text.contains("check        calls=1 total=0.001ms max=0.001ms units=0 ns/unit=-"),
            "{text}"
        );
        assert!(
            text.contains("calls=4 total=1250.006ms units=11"),
            "{text}"
        );
        assert!(!text.contains('\\'), "no paths in the report:\n{text}");

        let json = snapshot.to_json();
        assert_eq!(json["event"], "counters");
        assert_eq!(json["phases"][0]["phase"], "kit");
        assert_eq!(json["phases"][0]["total_ns"], 1_250_000_000u64);
        assert_eq!(json["phases"][1]["ns_per_unit"], 750.0);
        assert_eq!(json["phases"][2]["ns_per_unit"], serde_json::Value::Null);
        assert_eq!(
            json["total"],
            serde_json::json!({"calls": 4, "total_ns": 1_250_006_500u64, "units": 11})
        );
        assert_eq!(counters.to_json(), json, "Counters and its snapshot agree");
    }

    #[test]
    fn phase_names_round_trip() {
        for phase in Phase::ALL {
            assert_eq!(Phase::from_name(phase.name()), Some(phase));
        }
        assert_eq!(Phase::from_name("atlas"), None);
        assert_eq!(Phase::AtlasLoad.to_string(), "atlas_load");
    }

    #[test]
    fn take_counters_flag_spellings_and_folder_safety() {
        let v = |parts: &[&str]| parts.iter().map(|s| s.to_string()).collect::<Vec<String>>();
        // The pair form keeps plain `--debug` for the existing parsers and never
        // leaves `counters` behind to be taken as the folder.
        assert_eq!(
            take_counters_flag(&v(&["--debug", "counters", "proj", "--json"])).unwrap(),
            (v(&["--debug", "proj", "--json"]), true),
        );
        assert_eq!(
            take_counters_flag(&v(&["proj", "--debug=counters"])).unwrap(),
            (v(&["proj"]), true),
        );
        assert_eq!(
            take_counters_flag(&v(&["--debug-counters", "proj"])).unwrap(),
            (v(&["proj"]), true),
        );
        // Plain `--debug` and a folder literally named `counters` are untouched.
        assert_eq!(
            take_counters_flag(&v(&["--debug", "proj"])).unwrap(),
            (v(&["--debug", "proj"]), false),
        );
        assert_eq!(
            take_counters_flag(&v(&["counters"])).unwrap(),
            (v(&["counters"]), false),
        );
        // An unknown mode is a loud error naming the bad value.
        let err = take_counters_flag(&v(&["--debug=turbo"])).unwrap_err();
        assert!(err.contains("turbo"), "{err}");
        assert!(has_counters_flag(&v(&["--debug", "counters"])));
        assert!(!has_counters_flag(&v(&["--debug", "proj"])));
        assert!(!has_counters_flag(&v(&["--debug=turbo"])));
    }

    #[test]
    fn global_run_measures_real_parse_work_and_timer_scopes() {
        assert!(!is_enabled());
        assert!(end().is_none(), "nothing to end before begin");
        begin();
        assert!(is_enabled());

        let text = real_source();
        let parsed =
            global_measure(Phase::Parse, text.len() as u64, || uw_syntax::parse(&text)).unwrap();
        assert!(!parsed.items.is_empty());
        {
            let timer = PhaseTimer::start(Phase::Parse, text.len() as u64);
            let again = uw_syntax::parse(&text).unwrap();
            assert!(!again.items.is_empty());
            drop(timer);
        }
        global_add_units(Phase::Parse, 5);

        let snapshot = snapshot_global().expect("run in progress");
        let stats = snapshot.row(Phase::Parse).unwrap().stats;
        assert_eq!(stats.calls, 2, "one measure + one timer scope");
        assert_eq!(stats.units, 2 * text.len() as u64 + 5);
        assert!(stats.total_ns > 0, "real parses took measurable time");

        let ended = end().expect("the run that was begun");
        assert_eq!(ended, snapshot);
        assert!(!is_enabled());
        assert!(snapshot_global().is_none());
    }

    #[test]
    fn phase_timer_records_on_the_panic_path_too() {
        begin();
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let text = real_source();
            let _timer = PhaseTimer::start(Phase::Parse, text.len() as u64);
            let _ = uw_syntax::parse(&text).unwrap();
            panic!("simulated build failure inside the timed scope");
        }));
        assert!(outcome.is_err());
        let snapshot = end().expect("run still active after the panic");
        let row = snapshot
            .row(Phase::Parse)
            .expect("timer recorded during unwind");
        assert_eq!(row.stats.calls, 1);
        assert_eq!(row.stats.units, real_source().len() as u64);
        assert!(row.stats.total_ns > 0);
    }

    #[test]
    fn begin_restarts_and_print_report_ends_the_run() {
        begin();
        global_record(Phase::Emit, Duration::from_micros(10), 2);
        begin();
        let snapshot = snapshot_global().unwrap();
        assert!(snapshot.is_empty(), "a second begin discards the first run");
        assert!(
            print_report(false),
            "a begun run prints (text report on stderr)"
        );
        assert!(!is_enabled());
        assert!(
            !print_report(false),
            "no active run: nothing printed, false returned"
        );
        assert!(end().is_none());
    }

    #[test]
    fn nested_global_measure_records_both_phases() {
        begin();
        let text = real_source();
        let len = global_measure(Phase::Parse, text.len() as u64, || {
            global_measure(Phase::Check, 0, || text.len())
        });
        assert_eq!(len, text.len());
        let snapshot = end().unwrap();
        assert_eq!(snapshot.row(Phase::Parse).unwrap().stats.calls, 1);
        assert_eq!(snapshot.row(Phase::Check).unwrap().stats.calls, 1);
        assert_eq!(
            snapshot.row(Phase::Parse).unwrap().stats.units,
            text.len() as u64
        );
    }
}

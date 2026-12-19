//! End-to-end simulation of the repository's three real example mods
//! (`examples/alex`, `examples/company`, `examples/merchant`) through the real
//! compiler bridge: every project file is parsed and lowered with the checked-in
//! locks and atlas, loaded into `uw_sim::Vm`, and driven from `game.start`
//! through the menu entries, frame/day/hour triggers, dialogs, presentations,
//! scene-prop triggers and key/mission events the mods actually register.
//!
//! Three passes:
//! - a full sweep over every lowered block (menus, dialogs, screens with every
//!   overlay click, triggers, mission frames, campaign clock);
//! - the real playthroughs of the merchant routes/story branches and the
//!   company systems (town/camp economy, contracts, story council, training,
//!   battle plan, dice and the hub screens);
//! - assertions on the resulting state, so a silent no-op is a failure too.

use std::collections::BTreeSet;
use std::fs;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};

use uw_atlas::Atlas;
use uw_core::flows_lock::FlowsLock;
use uw_core::lower::{lower_with, CoreData, LowerOptions};
use uw_core::slots::SlotLock;
use uw_core::Lowered;
use uw_sim::{Arg, Op, PresentationTriggers, SimError, SlotSpace, Vm};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("repository root")
}

fn fixture_atlas() -> Atlas {
    let path = repo_root().join("crates/uw_core/tests/fixtures/atlas_kit.json");
    Atlas::from_path(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn staging_atlas() -> Option<Atlas> {
    let path = repo_root().join("target/uw-staging/atlas.json");
    if path.is_file() {
        Some(Atlas::from_path(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display())))
    } else {
        None
    }
}

struct Example {
    lowered: Lowered,
}

fn load_example(example: &str) -> Option<Example> {
    let dir = repo_root().join("examples").join(example);
    let mut sources = vec![(
        "main".to_owned(),
        "main.uw".to_owned(),
        fs::read_to_string(dir.join("main.uw")).expect("read main.uw"),
    )];
    for (shown, path) in uw_core::project::project_uw_files(&dir) {
        let stem = path.file_stem().unwrap().to_string_lossy().into_owned();
        sources.push((
            stem,
            shown,
            fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display())),
        ));
    }
    let lock_text = fs::read_to_string(dir.join("slots.lock")).unwrap_or_default();
    let lock = SlotLock::parse(&lock_text).expect("parse slots.lock");
    let flows_text = fs::read_to_string(dir.join("flows.lock")).unwrap_or_default();
    let flows = FlowsLock::parse(&flows_text).unwrap_or_else(|e| panic!("{example}/flows.lock: {e}"));
    let mut parsed: Vec<_> = sources
        .iter()
        .map(|(feature, shown, text)| {
            uw_core::parse(feature, shown, text)
                .unwrap_or_else(|e| panic!("{example}/{shown} parse failed: {e:?}"))
        })
        .collect();
    for file in &mut parsed {
        if let Some(part) = lock.module(&file.path) {
            file.module = part.to_owned();
        }
    }
    let mut data = CoreData::builtin().expect("builtin core data");
    data.flows_lock = flows;

    let staging = staging_atlas();
    let atlas = staging.clone().unwrap_or_else(fixture_atlas);
    match lower_with(&parsed, &atlas, &data, &lock, LowerOptions::default()) {
        Ok(lowered) => Some(Example { lowered }),
        Err(errors) => {
            if staging.is_none() {
                eprintln!(
                    "note: skipping {example} lowering on the stripped fixture atlas ({} errors, first: {})",
                    errors.len(),
                    errors.first().map(|e| e.to_string()).unwrap_or_default()
                );
                None
            } else {
                panic!(
                    "{example} lowering failed: {}",
                    errors
                        .iter()
                        .map(|e| e.to_string())
                        .collect::<Vec<_>>()
                        .join("\n")
                );
            }
        }
    }
}

fn to_sim_arg(arg: &uw_core::Arg) -> Arg {
    match arg {
        uw_core::Arg::Int(n) => Arg::Int(*n),
        uw_core::Arg::Local(s) => Arg::Local(s.clone()),
        uw_core::Arg::Global(s) => Arg::Global(s.clone()),
        uw_core::Arg::Reg(r) => Arg::Reg(*r),
        uw_core::Arg::Name(s) => Arg::Name(s.clone()),
        uw_core::Arg::ScriptIndex(s) => Arg::Name(s.clone()),
        uw_core::Arg::Text(s) => Arg::Text(s.clone()),
    }
}

fn to_sim_ops(ops: &[uw_core::Op]) -> Vec<Op> {
    ops.iter()
        .map(|op| Op {
            name: op.name.clone(),
            args: op.args.iter().map(to_sim_arg).collect(),
            neg: op.neg,
            this_or_next: op.this_or_next,
        })
        .collect()
}

fn panic_text(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_owned()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "<non-string panic payload>".to_owned()
    }
}

/// Native game scripts the company mod calls (`script.<name>`); the engine owns
/// their bodies, so the simulation registers minimal host stubs returning 0 (or a
/// fixed weekly wage) in `reg0`. Every other `call_script` target must exist in
/// the lowering.
const COMPANY_NATIVE_SCRIPTS: [&str; 3] = ["change_troop_renown", "game_get_total_wage", "party_calculate_strength"];

fn for_each_block(l: &Lowered, mut f: impl FnMut(&str, &[uw_core::Op])) {
    for (name, ops) in &l.scripts {
        f(&format!("script {name}"), ops);
    }
    for (name, ops) in &l.script_appends {
        f(&format!("append {name}"), ops);
    }
    for (name, ops) in &l.script_prepends {
        f(&format!("prepend {name}"), ops);
    }
    for (name, ops) in &l.menu_appends {
        f(&format!("menu_append {name}"), ops);
    }
    for (_, name, ops) in &l.overrides {
        if let Some(ops) = ops {
            f(&format!("override {name}"), ops);
        }
    }
    for (i, t) in l.mission_triggers.iter().enumerate() {
        f(&format!("mission_trigger[{i}].cond"), &t.conditions);
        f(&format!("mission_trigger[{i}].body"), &t.body);
    }
    for (i, t) in l.simple_triggers.iter().enumerate() {
        f(&format!("simple_trigger[{i}]"), &t.body);
    }
    for p in &l.presentations {
        f(&format!("presentation[{}].on_load", p.name), &p.on_load);
        f(&format!("presentation[{}].on_run", p.name), &p.on_run);
        for (ti, ops) in &p.others {
            f(&format!("presentation[{}].{ti}", p.name), ops);
        }
    }
    for m in &l.menus {
        f(&format!("menu[{}].enter", m.name), &m.enter);
        for o in &m.options {
            f(&format!("menu[{}].{} cond", m.name, o.id), &o.condition);
            f(&format!("menu[{}].{} body", m.name, o.id), &o.consequence);
        }
    }
    for (menu, o) in &l.menu_options {
        f(&format!("menu_option[{menu}].{} cond", o.id), &o.condition);
        f(&format!("menu_option[{menu}].{} body", o.id), &o.consequence);
    }
    for (i, d) in l.dialog_lines.iter().enumerate() {
        f(&format!("dialog[{i}].cond"), &d.condition);
        f(&format!("dialog[{i}].body"), &d.consequence);
    }
    for (record, ti, ops) in &l.scene_prop_triggers {
        f(&format!("scene_prop[{record}].{ti}"), ops);
    }
    for (record, ti, ops) in &l.item_triggers {
        f(&format!("item[{record}].{ti}"), ops);
    }
    for (record, ti, ops) in &l.map_icon_triggers {
        f(&format!("map_icon[{record}].{ti}"), ops);
    }
}

/// Every `call_script` target that is neither a lowered script nor a known Native
/// host script of this example.
fn missing_call_targets(l: &Lowered) -> BTreeSet<String> {
    let defined: BTreeSet<&str> = l.scripts.iter().map(|(name, _)| name.as_str()).collect();
    let mut missing = BTreeSet::new();
    for_each_block(l, |_, ops| {
        for op in ops {
            if op.name != "call_script" {
                continue;
            }
            if let Some(
                uw_core::Arg::Name(target) | uw_core::Arg::Text(target) | uw_core::Arg::ScriptIndex(target),
            ) = op.args.first()
            {
                let bare = target.strip_prefix("script_").unwrap_or(target);
                if !defined.contains(target.as_str()) && !defined.contains(bare) {
                    missing.insert(bare.to_owned());
                }
            }
        }
    });
    missing
}

/// One driven simulation: the VM plus every failed block (error or panic).
struct Runner {
    vm: Vm,
    example: &'static str,
    failures: Vec<String>,
    blocks: usize,
    bodies_run: BTreeSet<String>,
    conditions_false: BTreeSet<String>,
    /// Writes to overlays the same handler just closed with `duration = 0`:
    /// Warband keeps the handles until the frame ends; the sim's strict
    /// presentation model retires them at once (owner-game item, not an op error).
    post_close_overlay_writes: usize,
    /// `store_random_in_range(low, low)` calls from the example source (company
    /// `camp.uw:115` uses `random_in_range(0, n - 1)`): the engine returns the
    /// low bound for an empty range; the sim's strict V01 contract refuses it.
    empty_random_ranges: usize,
}

impl Runner {
    fn new(example: &'static str, lowered: &Lowered, supported: &[&str]) -> Self {
        let mut runner = Runner {
            vm: Vm::new(),
            example,
            failures: Vec::new(),
            blocks: 0,
            bodies_run: BTreeSet::new(),
            conditions_false: BTreeSet::new(),
            post_close_overlay_writes: 0,
            empty_random_ranges: 0,
        };
        // The driver runs many frames and hours through one VM; the engine has no
        // cumulative step cap, so raise the sim's safety cap for this long playthrough.
        runner.vm.step_limit = 200_000_000;
        if example == "company" {
            // Host truth: Native's town and village parties exist before `game.start`
            // so the world feature's list fill and 12-hour events have real targets.
            // Kit constants (`slot_party_type`, `spt_town`) are symbolic names in the
            // lowering; resolve them on the VM so get_slot sees the same ids.
            let slot = runner.vm.resolve_name("slot_party_type");
            let town_kind = runner.vm.resolve_name("spt_town");
            let village_kind = runner.vm.resolve_name("spt_village");
            for (name, kind) in [
                ("p_town_1", town_kind),
                ("p_town_2", town_kind),
                ("p_town_4", town_kind),
                ("p_town_6", town_kind),
                ("p_village_1", village_kind),
                ("p_village_2", village_kind),
            ] {
                let id = runner.vm.resolve_name(name);
                runner.vm.parties.push(id);
                runner.vm.set_slot(SlotSpace::Party, id, slot, kind);
            }
        }
        for (name, ops) in &lowered.scripts {
            for op in ops {
                if !supported.contains(&op.name.as_str()) {
                    runner.fail(&format!("script {name}"), &format!("unsupported op {}", op.name));
                }
            }
            runner.vm.add_script(name.clone(), to_sim_ops(ops));
        }
        for (name, ops) in &lowered.script_prepends {
            runner.vm.add_script(format!("__before_{name}"), to_sim_ops(ops));
        }
        for (table, id, body) in &lowered.overrides {
            if table == "scripts" {
                runner.vm.add_script(id.clone(), to_sim_ops(body.as_deref().unwrap_or(&[])));
            }
        }
        if example == "company" {
            for name in COMPANY_NATIVE_SCRIPTS {
                let value = if name == "game_get_total_wage" { 7 } else { 0 };
                runner
                    .vm
                    .add_script(name, vec![Op::new("assign", vec![Arg::Reg(0), Arg::Int(value)])]);
            }
        }
        for p in &lowered.presentations {
            let id = runner.vm.resolve_name(&format!("prsnt_{}", p.name));
            let find = |ti: &str| {
                p.others
                    .iter()
                    .find(|(name, _)| name == ti)
                    .map(|(_, ops)| to_sim_ops(ops))
                    .unwrap_or_default()
            };
            runner.vm.register_presentation(
                id,
                PresentationTriggers {
                    on_load: to_sim_ops(&p.on_load),
                    on_run: to_sim_ops(&p.on_run),
                    on_event_state_change: find("ti_on_presentation_event_state_change"),
                    on_mouse_enter_leave: find("ti_on_presentation_mouse_enter_leave"),
                    on_mouse_press: find("ti_on_presentation_mouse_press"),
                },
            );
        }
        for (name, ops) in &lowered.script_appends {
            if name == "game_start" {
                runner.run_ops("game_start append", &to_sim_ops(ops), true);
            } else {
                runner.vm.add_script(format!("__after_{name}"), to_sim_ops(ops));
            }
        }
        runner
    }

    fn fail(&mut self, label: &str, message: &str) {
        self.failures.push(format!("[{}] {label}: {message}", self.example));
    }

    /// Runs an op block; `record` marks it as an exercised body for coverage.
    fn run_ops(&mut self, label: &str, ops: &[Op], record: bool) -> Option<bool> {
        self.blocks += 1;
        if record {
            self.bodies_run.insert(label.to_owned());
        }
        let result = catch_unwind(AssertUnwindSafe(|| self.vm.run_ops(ops)));
        match result {
            Ok(Ok(ok)) => Some(ok),
            Ok(Err(e)) => {
                self.record_error(label, &e);
                None
            }
            Err(payload) => {
                self.fail(label, &format!("PANIC: {}", panic_text(&*payload)));
                None
            }
        }
    }

    fn record_error(&mut self, label: &str, error: &SimError) {
        if matches!(
            error,
            SimError::InvalidRange { op, low, high } if op == "store_random_in_range" && low == high
        ) {
            self.empty_random_ranges += 1;
        } else {
            self.fail(label, &format!("error: {error}"));
        }
    }

    fn call(&mut self, label: &str, script: &str, params: &[i64]) -> Option<bool> {
        self.blocks += 1;
        let result = catch_unwind(AssertUnwindSafe(|| self.vm.call(script, params)));
        match result {
            Ok(Ok(ok)) => Some(ok),
            Ok(Err(e)) => {
                self.record_error(&format!("{label} ({script})"), &e);
                None
            }
            Err(payload) => {
                self.fail(label, &format!("PANIC in {script}: {}", panic_text(&*payload)));
                None
            }
        }
    }

    /// Evaluates a condition block and runs the body when it holds (empty holds).
    fn guarded(&mut self, label: &str, cond: &[uw_core::Op], body: &[uw_core::Op]) -> bool {
        self.guarded_sim(label, &to_sim_ops(cond), &to_sim_ops(body))
    }

    fn guarded_sim(&mut self, label: &str, cond: &[Op], body: &[Op]) -> bool {
        let holds = if cond.is_empty() {
            true
        } else {
            self.run_ops(&format!("{label} condition"), cond, false).unwrap_or(false)
        };
        if holds {
            self.run_ops(&format!("{label} body"), body, true);
            true
        } else {
            self.conditions_false.insert(format!("{label} body"));
            false
        }
    }

    fn set_trigger_params(&mut self, params: &[i64]) {
        self.vm.trigger_params = params.to_vec();
    }

    fn set_town(&mut self, town: &str) {
        let id = self.vm.resolve_name(town);
        self.vm.set_global("current_town", id);
    }

    fn press_all_keys(&mut self) {
        for key in 0..2000 {
            self.vm.v09.keys_down.insert(key);
            self.vm.v09.keys_clicked.insert(key);
            self.vm.v09.game_keys_down.insert(key);
            self.vm.v09.game_keys_clicked.insert(key);
        }
    }

    fn release_all_keys(&mut self) {
        self.vm.v09.keys_down.clear();
        self.vm.v09.keys_clicked.clear();
        self.vm.v09.game_keys_down.clear();
        self.vm.v09.game_keys_clicked.clear();
    }

    fn menu_enter(&mut self, l: &Lowered, menu_suffix: &str) {
        let menu = l
            .menus
            .iter()
            .find(|m| m.name.ends_with(menu_suffix))
            .unwrap_or_else(|| panic!("no own menu ending with {menu_suffix}"));
        self.run_ops(
            &format!("menu[{}].enter", menu.name),
            &to_sim_ops(&menu.enter),
            true,
        );
    }

    fn menu_option(&mut self, l: &Lowered, menu_suffix: &str, opt_suffix: &str) -> bool {
        let menu = l
            .menus
            .iter()
            .find(|m| m.name.ends_with(menu_suffix))
            .unwrap_or_else(|| panic!("no own menu ending with {menu_suffix}"));
        let opt = menu
            .options
            .iter()
            .find(|o| o.id.ends_with(opt_suffix))
            .unwrap_or_else(|| panic!("no option ending with {opt_suffix} in {}", menu.name));
        let label = format!("menu[{}].option[{}]", menu.name, opt.id);
        self.guarded(&label, &opt.condition, &opt.consequence)
    }

    fn native_option(&mut self, l: &Lowered, menu_name: &str, opt_suffix: &str) -> bool {
        let (menu, opt) = l
            .menu_options
            .iter()
            .find(|(m, o)| m == menu_name && o.id.ends_with(opt_suffix))
            .unwrap_or_else(|| panic!("no Native option ending with {opt_suffix} on {menu_name}"));
        let label = format!("menu_option[{menu}].{}", opt.id);
        self.guarded(&label, &opt.condition, &opt.consequence)
    }

    fn tick_hours(&mut self, l: &Lowered, hours: usize) {
        for _ in 0..hours {
            self.vm.advance_game_hours(1);
            for (i, t) in l.simple_triggers.iter().enumerate() {
                self.run_ops(
                    &format!("simple_trigger[{i}]"),
                    &to_sim_ops(&t.body),
                    true,
                );
            }
        }
    }

    fn host_presentation_event(&mut self, label: &str, overlay: i64) {
        let result = catch_unwind(AssertUnwindSafe(|| {
            self.vm.presentation_event_state_change(overlay, 1, None)?;
            self.vm.presentation_frame(33)
        }));
        match result {
            Ok(Ok(())) => {}
            Ok(Err(e)) => {
                if matches!(e, SimError::InvalidOverlay { .. }) && self.vm.current_presentation.is_none() {
                    self.post_close_overlay_writes += 1;
                } else {
                    self.fail(label, &format!("error: {e}"));
                }
            }
            Err(payload) => self.fail(label, &format!("PANIC: {}", panic_text(&*payload))),
        }
    }

    /// Runs one frame and clicks every overlay of the active presentation (with
    /// all keys pressed once so `key.pressed` guards inside `on run` also fire).
    fn pump_current_presentation(&mut self, label: &str) {
        let Some(id) = self.vm.current_presentation else { return };
        let overlays: Vec<i64> = self
            .vm
            .overlays
            .iter()
            .filter(|(_, o)| o.presentation == Some(id))
            .map(|(overlay_id, _)| *overlay_id)
            .collect();
        self.press_all_keys();
        if let Err(e) = self.vm.presentation_frame(33) {
            self.fail(label, &format!("presentation_frame error: {e}"));
        }
        self.release_all_keys();
        for overlay in overlays {
            if self.vm.current_presentation != Some(id) {
                break;
            }
            self.host_presentation_event(&format!("{label} event"), overlay);
        }
    }
}

fn boot(example: &'static str, ex: &Example) -> Runner {
    let l = &ex.lowered;
    let supported = uw_sim::supported_ops();
    let missing = missing_call_targets(l);
    let expected: BTreeSet<String> = match example {
        "company" => COMPANY_NATIVE_SCRIPTS.iter().map(|s| (*s).to_owned()).collect(),
        _ => BTreeSet::new(),
    };
    assert_eq!(
        missing, expected,
        "{example}: call targets that are neither lowered nor a known Native host script"
    );
    let mut r = Runner::new(example, l, supported);
    // Native menu enter blocks the mod appends to; the second start_phase_2 return
    // takes the else branch (screen.map()).
    for (name, ops) in &l.menu_appends {
        r.run_ops(&format!("menu_append[{name}]"), &to_sim_ops(ops), true);
        if name == "start_phase_2" {
            r.run_ops(
                &format!("menu_append[{name}] second"),
                &to_sim_ops(ops),
                true,
            );
        }
    }
    if example == "alex" || example == "company" {
        // Host truth for the lord dialog: the hinted troop is a kingdom hero with
        // player relation 15; kit constants are symbolic names in the lowering.
        let lord = r.vm.resolve_name("trp_kingdom_1_lord");
        let occupation_slot = r.vm.resolve_name("slot_troop_occupation");
        let hero_occupation = r.vm.resolve_name("slto_kingdom_hero");
        let relation_slot = r.vm.resolve_name("slot_troop_player_relation");
        r.vm.set_slot(SlotSpace::Troop, lord, occupation_slot, hero_occupation);
        r.vm.set_slot(SlotSpace::Troop, lord, relation_slot, 15);
        r.vm.set_global("g_talk_troop", lord);
    }
    r
}

/// Broad sweep of every block the lowering produces, starting from a fresh boot.
fn sweep(example: &'static str, ex: &Example) -> Runner {
    let l = &ex.lowered;
    let mut r = boot(example, ex);

    // Own menus: enter block, then every option whose condition holds.
    for menu in &l.menus {
        r.run_ops(
            &format!("menu[{}].enter", menu.name),
            &to_sim_ops(&menu.enter),
            true,
        );
        for opt in &menu.options {
            r.guarded(
                &format!("menu[{}].option[{}]", menu.name, opt.id),
                &opt.condition,
                &opt.consequence,
            );
        }
    }
    for (menu, opt) in &l.menu_options {
        r.guarded(
            &format!("menu_option[{menu}].{}", opt.id),
            &opt.condition,
            &opt.consequence,
        );
    }
    for (i, line) in l.dialog_lines.iter().enumerate() {
        r.guarded(
            &format!("dialog[{i}] {}->{}", line.from, line.to),
            &line.condition,
            &line.consequence,
        );
    }
    for (record, ti, ops) in &l.scene_prop_triggers {
        r.set_trigger_params(&[0, 0, 0, 40]);
        r.run_ops(&format!("scene_prop[{record}].{ti}"), &to_sim_ops(ops), true);
    }
    for (record, ti, ops) in &l.item_triggers {
        r.set_trigger_params(&[0, 0, 0, 40]);
        r.run_ops(&format!("item[{record}].{ti}"), &to_sim_ops(ops), true);
    }
    for (record, ti, ops) in &l.map_icon_triggers {
        r.set_trigger_params(&[0, 0, 0, 40]);
        r.run_ops(&format!("map_icon[{record}].{ti}"), &to_sim_ops(ops), true);
    }

    // Presentations: open each screen from its own fresh boot, tick its on_run,
    // then click every overlay index on a fresh open (so each button branch runs
    // even when a click closes or swaps the screen).
    let mut presentation_runners = Vec::new();
    for p in &l.presentations {
        let mut pr = boot(example, ex);
        let prsnt = format!("prsnt_{}", p.name);
        let open = vec![Op::new("start_presentation", vec![Arg::Name(prsnt.clone())])];
        pr.run_ops(&format!("presentation[{}].open", p.name), &open, true);
        let id = pr.vm.resolve_name(&prsnt);
        pr.pump_current_presentation(&format!("presentation[{}]", p.name));
        let count = pr
            .vm
            .overlays
            .values()
            .filter(|o| o.presentation == Some(id))
            .count();
        for k in 0..count {
            pr.run_ops(&format!("presentation[{}].open#{k}", p.name), &open, false);
            let overlay = pr
                .vm
                .overlays
                .iter()
                .filter(|(_, o)| o.presentation == Some(id))
                .map(|(overlay_id, _)| *overlay_id)
                .nth(k);
            if let Some(overlay) = overlay {
                pr.host_presentation_event(&format!("presentation[{}] click#{k}", p.name), overlay);
            }
        }
        // Esc while this presentation is up closes it through its trigger.
        pr.run_ops(&format!("presentation[{}].open for esc", p.name), &open, false);
        for t in &l.mission_triggers {
            if matches!(&t.when, uw_core::TriggerWhen::Event(ev) if ev == "ti_escape_pressed") {
                pr.guarded("mission[ti_escape_pressed]", &t.conditions, &t.body);
            }
        }
        presentation_runners.push(pr);
    }
    for pr in &presentation_runners {
        r.failures.extend(pr.failures.iter().cloned());
        r.bodies_run.extend(pr.bodies_run.iter().cloned());
        r.post_close_overlay_writes += pr.post_close_overlay_writes;
        r.empty_random_ranges += pr.empty_random_ranges;
    }

    // Mission: start triggers, one event per trigger, then the frame dispatcher.
    r.set_trigger_params(&[0, 1, 40, 7]);
    for t in &l.mission_triggers {
        match &t.when {
            uw_core::TriggerWhen::Event(ev)
                if ev == "ti_before_mission_start" || ev == "ti_after_mission_start" =>
            {
                r.guarded(&format!("mission[{ev}]"), &t.conditions, &t.body);
            }
            uw_core::TriggerWhen::Event(ev) => {
                r.set_trigger_params(&[0, 1, 40, 7]);
                r.guarded(&format!("mission[{ev}]"), &t.conditions, &t.body);
            }
            uw_core::TriggerWhen::Interval(_) => {}
        }
    }
    let has_frame_dispatcher = l.scripts.iter().any(|(name, _)| name == "uw_mission_frame");
    for frame in 0..(if has_frame_dispatcher { 400 } else { 0 }) {
        if frame == 5 {
            r.press_all_keys();
        }
        if frame == 6 {
            r.release_all_keys();
        }
        r.vm.advance_mission_ms(33);
        let result = r.call(&format!("mission_frame[{frame}]"), "uw_mission_frame", &[]);
        if result.is_none() {
            break;
        }
    }

    // Campaign clock: eight days of simple triggers (game clock + map flow step).
    r.tick_hours(l, 24 * 8);
    r
}

fn finish_sweep(example: &'static str, r: &Runner) -> String {
    if !r.failures.is_empty() {
        panic!(
            "{example} simulation failures ({}):\n{}",
            r.failures.len(),
            r.failures.join("\n")
        );
    }
    format!(
        "{example}: {} blocks exercised, {} steps, {} failures, {} post-close overlay writes, {} empty random ranges",
        r.bodies_run.len(),
        r.vm.steps,
        r.failures.len(),
        r.post_close_overlay_writes,
        r.empty_random_ranges
    )
}

fn lowering_shape(l: &Lowered) -> String {
    let mut blocks = 0usize;
    let mut total_ops = 0usize;
    let mut distinct = BTreeSet::new();
    for_each_block(l, |_, ops| {
        blocks += 1;
        total_ops += ops.len();
        for op in ops {
            distinct.insert(op.name.clone());
        }
    });
    format!(
        "scripts={} appends={} prepends={} overrides={} mission_triggers={} simple_triggers={} presentations={} menus={} menu_appends={} menu_options={} dialogs={} scene_prop_triggers={} item_triggers={} map_icon_triggers={} blocks={blocks} ops={total_ops} distinct_ops={}",
        l.scripts.len(),
        l.script_appends.len(),
        l.script_prepends.len(),
        l.overrides.len(),
        l.mission_triggers.len(),
        l.simple_triggers.len(),
        l.presentations.len(),
        l.menus.len(),
        l.menu_appends.len(),
        l.menu_options.len(),
        l.dialog_lines.len(),
        l.scene_prop_triggers.len(),
        l.item_triggers.len(),
        l.map_icon_triggers.len(),
        distinct.len(),
    )
}

fn never_guards(r: &Runner) -> Vec<&String> {
    r.conditions_false
        .iter()
        .filter(|label| !r.bodies_run.contains(*label))
        .collect()
}

#[test]
fn alex_runs_end_to_end() {
    let Some(ex) = load_example("alex") else { return };
    let r = sweep("alex", &ex);
    let summary = finish_sweep("alex", &r);
    let never = never_guards(&r);
    println!(
        "alex lowering: {}\n{summary}\nalex guards never true ({}): {never:?}",
        lowering_shape(&ex.lowered),
        never.len()
    );
}

// ---------------------------------------------------------------------------
// Merchant: the real route loop, late delivery, lost cargo, seal, caravan,
// empty chest and the story choices/endings.
// ---------------------------------------------------------------------------

struct MerchantPlan {
    seal: &'static str, // "road", "town" or "none"
    late_cycle: Option<usize>,
    lost_cargo: bool,
    veyra: &'static str, // "accept", "reject", "defer" or "none"
    sandik: &'static str, // "take", "return" or "none"
    ending: &'static str, // "keep", "sell", "expose", "burn" or "none"
    ending_road: bool,
}

fn merchant_plan(plan: &MerchantPlan, ex: &Example) -> Runner {
    let l = &ex.lowered;
    let mut r = boot("merchant", ex);
    // The mod starts two persistent status screens in `game.start`; the sim keeps
    // one presentation slot, so the first screen's overlay id is retired while
    // its `*_hud_on` flag stays set and every later `set_status` would write the
    // retired id (strict V08 InvalidOverlay). Turn those HUD text writes off so
    // the route/story logic itself runs to the end; the status screens' own
    // `on_load`/event bodies are covered by the fresh-runner sweep above.
    r.vm.set_global("uw_story_story_hud_on", 0);
    r.vm.set_global("uw_trading_merchant_hud_on", 0);
    let take_opts = ["merchant_take_oil", "merchant_take_wool", "merchant_take_ale"];
    let origins = ["p_town_6", "p_town_4", "p_town_2"];
    let destinations = ["p_town_4", "p_town_2", "p_town_6"];
    let cargo = ["itm_oil", "itm_wool", "itm_ale"];

    for cycle in 0..3usize {
        for (leg, (&origin, &destination)) in origins.iter().zip(destinations.iter()).enumerate() {
            r.set_town(origin);
            // On the third ring, run the guild caravan before taking this ring's leg.
            if cycle == 2 && leg == 0 {
                assert!(
                    r.native_option(l, "town", "caravan_send"),
                    "caravan dispatch must be available with enough gold"
                );
                r.pump_current_presentation("merchant[caravan_send]");
                r.tick_hours(l, 1);
                r.tick_hours(l, 24);
                r.pump_current_presentation("merchant[sandik_card]");
                match plan.sandik {
                    "take" => assert!(r.native_option(l, "town", "story_sandik_take")),
                    "take_road" => assert!(r.native_option(l, "camp", "story_sandik_take_road")),
                    "return" => assert!(r.native_option(l, "town", "story_sandik_return")),
                    "return_road" => assert!(r.native_option(l, "camp", "story_sandik_return_road")),
                    _ => {}
                }
            }
            r.menu_enter(l, "merchant_ledger");
            r.menu_option(l, "merchant_ledger", "merchant_balance");
            r.menu_option(l, "merchant_ledger", "merchant_wait");
            r.menu_enter(l, "merchant_ledger");
            assert!(
                r.menu_option(l, "merchant_ledger", take_opts[leg]),
                "cycle {cycle} leg {leg}: route take must be available"
            );
            if plan.lost_cargo && cycle == 1 && leg == 1 {
                // Lose the cargo from the inventory, return to the origin and buy a replacement.
                r.run_ops(
                    "merchant[lose_cargo]",
                    &[
                        Op::new("troop_remove_item", vec![Arg::Int(0), Arg::Name(cargo[leg].to_owned())]),
                    ],
                    true,
                );
                r.menu_enter(l, "merchant_ledger");
                assert!(
                    r.menu_option(l, "merchant_ledger", "merchant_replace"),
                    "lost cargo replacement must be available at the origin"
                );
            }
            // Break the seal while carrying the cargo.
            let want_seal = match plan.seal {
                "road" => cycle <= 2,
                "town" => cycle <= 2 && leg != 2,
                _ => false,
            };
            if want_seal {
                let broke = if plan.seal == "road" {
                    // On the road: not in any of the three guild towns.
                    let origin = r.vm.global("current_town");
                    r.set_town("p_town_1");
                    let ok = r.native_option(l, "camp", "story_break_seal_road");
                    r.vm.set_global("current_town", origin);
                    ok
                } else {
                    r.native_option(l, "town", "story_break_seal")
                };
                assert!(
                    broke,
                    "cycle {cycle} leg {leg}: seal should be breakable (active={} seal={} step={} deliveries={} cycles={} gold={} inv={:?} failures={:?})",
                    r.vm.global("uw_trading_merchant_active"),
                    r.vm.global("uw_story_story_seal_current"),
                    r.vm.global("uw_trading_merchant_step"),
                    r.vm.global("uw_trading_merchant_deliveries"),
                    r.vm.global("uw_trading_merchant_cycles"),
                    r.vm.global("player_gold"),
                    r.vm.troop_items.get(&0),
                    r.failures,
                );
                r.pump_current_presentation("merchant[frag_card]");
            }
            // Bridge memory: a road day outside the three cities while carrying toward Suno.
            if cycle == 1 && leg == 0 {
                r.set_town("p_town_1");
                r.tick_hours(l, 24);
                r.pump_current_presentation("merchant[bridge_card]");
            }
            // Late delivery: more than seven days on this leg.
            if plan.late_cycle == Some(cycle) && leg == 2 {
                r.tick_hours(l, 24 * 7);
            }
            r.set_town(destination);
            r.menu_enter(l, "merchant_ledger");
            // The story reacts to the delivery on the next day tick.
            r.tick_hours(l, 24);
            r.pump_current_presentation("merchant[day_story_card]");
            // Story decisions available in town.
            match plan.veyra {
                "accept" => {
                    r.native_option(l, "town", "story_veyra_accept");
                }
                "reject" => {
                    r.native_option(l, "town", "story_veyra_reject");
                }
                "defer" => {
                    r.native_option(l, "town", "story_veyra_defer");
                }
                _ => {}
            }
            if plan.ending != "none" && !plan.ending_road {
                let opt = format!("story_end_{}", plan.ending);
                r.native_option(l, "town", &opt);
            }
            if plan.ending_road {
                let opt = format!("story_end_{}_road", plan.ending);
                r.native_option(l, "camp", &opt);
            }
        }
    }
    r.pump_current_presentation("merchant[final_card]");
    r
}

#[test]
fn merchant_runs_end_to_end() {
    let Some(ex) = load_example("merchant") else { return };
    let sweep_r = sweep("merchant", &ex);
    let sweep_summary = finish_sweep("merchant", &sweep_r);

    // Full three-ring playthroughs: every ending from both the town and the camp
    // menu, every Veyra answer, the empty-chest take/return, late delivery, lost
    // cargo replacement, seal broken on the road and in town, and the caravan.
    let plans = [
        MerchantPlan { seal: "road", late_cycle: None, lost_cargo: false, veyra: "accept", sandik: "take", ending: "keep", ending_road: false },
        MerchantPlan { seal: "road", late_cycle: None, lost_cargo: false, veyra: "accept", sandik: "take_road", ending: "keep", ending_road: true },
        MerchantPlan { seal: "town", late_cycle: Some(2), lost_cargo: true, veyra: "reject", sandik: "return", ending: "sell", ending_road: false },
        MerchantPlan { seal: "road", late_cycle: None, lost_cargo: false, veyra: "reject", sandik: "return_road", ending: "sell", ending_road: true },
        MerchantPlan { seal: "road", late_cycle: None, lost_cargo: false, veyra: "defer", sandik: "take", ending: "burn", ending_road: false },
        MerchantPlan { seal: "road", late_cycle: None, lost_cargo: false, veyra: "defer", sandik: "return_road", ending: "burn", ending_road: true },
        MerchantPlan { seal: "town", late_cycle: None, lost_cargo: false, veyra: "defer", sandik: "take", ending: "expose", ending_road: false },
        MerchantPlan { seal: "road", late_cycle: None, lost_cargo: false, veyra: "defer", sandik: "take_road", ending: "expose", ending_road: true },
    ];
    let mut states = Vec::new();
    let mut all_bodies: BTreeSet<String> = sweep_r.bodies_run.clone();
    let mut all_false: BTreeSet<String> = sweep_r.conditions_false.clone();
    for (i, plan) in plans.iter().enumerate() {
        let r = merchant_plan(plan, &ex);
        assert!(
            r.failures.is_empty(),
            "merchant playthrough {i} failures:\n{}",
            r.failures.join("\n")
        );
        all_bodies.extend(r.bodies_run.iter().cloned());
        all_false.extend(r.conditions_false.iter().cloned());
        // UW feature variables are stored in thousandths; read them as whole numbers.
        let read = |name: &str| r.vm.global(name) / 1000;
        let gold = r.vm.troop_gold.get(&0).copied().unwrap_or(0);
        states.push(format!(
            "plan{i}: deliveries={} cycles={} rep={} gold={} late={} trips={} ending={} frags={}/{}/{} tolin={} veyra_trust={} sera_trust={} sandik={} active={}",
            read("uw_trading_merchant_deliveries"),
            read("uw_trading_merchant_cycles"),
            read("uw_trading_merchant_reputation"),
            gold,
            read("uw_trading_merchant_late_deliveries"),
            read("uw_trading_merchant_caravan_trips"),
            read("uw_story_ending_id"),
            read("uw_story_frag_knows_suno"),
            read("uw_story_frag_knows_tihr"),
            read("uw_story_frag_knows_praven"),
            read("uw_story_tolin_memory"),
            read("uw_story_veyra_trust"),
            read("uw_story_sera_trust"),
            read("uw_story_sandik_decision"),
            read("uw_trading_merchant_active"),
        ));
    }
    println!("merchant lowering: {}\n{sweep_summary}", lowering_shape(&ex.lowered));
    let missed: Vec<&String> = all_false.iter().filter(|label| !all_bodies.contains(*label)).collect();
    assert!(missed.is_empty(), "merchant guards never true across sweep + plans: {missed:?}");
    println!("merchant combined guards missed: {}", missed.len());
    for s in &states {
        println!("{s}");
    }
    // Assert real outcomes: 9 deliveries, 3 completed rings, all four endings reachable.
    for (i, plan) in plans.iter().enumerate() {
        let expected_ending = match plan.ending {
            "keep" => 1,
            "expose" => 2,
            "sell" => 3,
            _ => 4,
        };
        assert!(
            states[i].contains(&format!("deliveries=9 cycles=3")),
            "plan {i} did not finish three rings: {}",
            states[i]
        );
        assert!(
            states[i].contains(&format!("ending={expected_ending}")),
            "plan {i} ({}) did not reach its ending {expected_ending}: {}",
            plan.ending,
            states[i]
        );
    }
    assert!(states[2].contains("late=1"), "late delivery must be recorded: {}", states[2]);
    assert!(states[0].contains("tolin=1"), "bridge memory must be recorded: {}", states[0]);
    assert!(states[0].contains("trips=1"), "caravan round trip must be booked: {}", states[0]);
}

// ---------------------------------------------------------------------------
// Company: the systems behind every town/camp menu, story chapter and screen.
// ---------------------------------------------------------------------------

fn run_mission_event(r: &mut Runner, l: &Lowered, event: &str, params: &[i64]) {
    r.set_trigger_params(params);
    for t in &l.mission_triggers {
        if matches!(&t.when, uw_core::TriggerWhen::Event(ev) if ev == event) {
            r.guarded(&format!("company_mission[{event}]"), &t.conditions, &t.body);
        }
    }
}

fn company_dialog_pass(r: &mut Runner, l: &Lowered) {
    for (i, line) in l.dialog_lines.iter().enumerate() {
        r.guarded(
            &format!("company_dialog[{i}] {}->{}", line.from, line.to),
            &line.condition,
            &line.consequence,
        );
    }
}

fn company_playthrough(ex: &Example) -> Runner {
    let l = &ex.lowered;
    let mut r = boot("company", ex);
    assert_eq!(r.vm.global("uw_world_wld_town_count") / 1000, 4, "host towns seeded before game.start");
    assert_eq!(r.vm.global("uw_world_wld_village_count") / 1000, 2, "host villages seeded before game.start");
    r.set_town("p_town_6");
    // Host truth: the hinted lord is a kingdom hero (`slot_troop_occupation` and
    // `slto.kingdom_hero` are symbolic kit names in the lowering).
    let lord = r.vm.resolve_name("trp_kingdom_1_lord");
    let occupation_slot = r.vm.resolve_name("slot_troop_occupation");
    let hero_occupation = r.vm.resolve_name("slto_kingdom_hero");
    r.vm.set_slot(SlotSpace::Troop, lord, occupation_slot, hero_occupation);
    r.vm.set_global("g_talk_troop", lord);

    // First dialog pass at rank 0: tavern meeting (met = 1), member talk (no
    // party stacks => player tells his own tale), merchant gossip, lord < rank 2.
    company_dialog_pass(&mut r, l);
    r.pump_current_presentation("company[chapter_one_from_dialog]");
    // Camp tales before any hire: no stacks, so the solo tale branch runs.
    r.native_option(l, "camp", "tales");

    // Town economy: guard favour, town contract, hire a sergeant, pay the men.
    for _ in 0..3 {
        r.native_option(l, "town", "eco_guards");
    }
    r.native_option(l, "town", "eco_contract");
    r.native_option(l, "town", "eco_hire");
    r.native_option(l, "town", "eco_pay");
    r.menu_enter(l, "uw_economy_payroll");
    r.menu_option(l, "uw_economy_payroll", "uw_economy_pay_now");
    r.menu_option(l, "uw_economy_payroll", "uw_economy_leave");
    r.native_option(l, "town", "eco_ledger");
    r.pump_current_presentation("company[ledger]");

    // Contracts: tear a hunt and an escort, finish a garrison, let a hunt expire.
    r.native_option(l, "town", "contract_board");
    r.menu_enter(l, "uw_contracts_contract_board");
    r.menu_option(l, "uw_contracts_contract_board", "uw_contracts_take_hunt");
    r.menu_option(l, "uw_contracts_contract_board", "uw_contracts_read_papers");
    r.pump_current_presentation("company[contract_papers]");
    r.menu_option(l, "uw_contracts_contract_board", "uw_contracts_tear_papers");
    r.menu_option(l, "uw_contracts_contract_board", "uw_contracts_take_escort");
    r.menu_option(l, "uw_contracts_contract_board", "uw_contracts_tear_papers");
    r.menu_option(l, "uw_contracts_contract_board", "uw_contracts_take_garrison");
    r.tick_hours(l, 24 * 5);
    r.pump_current_presentation("company[garrison_done]");
    r.menu_enter(l, "uw_contracts_contract_board");
    r.menu_option(l, "uw_contracts_contract_board", "uw_contracts_take_hunt");
    r.tick_hours(l, 24 * 4);
    r.pump_current_presentation("company[hunt_expired]");

    // Camp: feast, dice, drill + call-off + completed drill, pay chest, quarters.
    r.native_option(l, "camp", "feast");
    r.native_option(l, "camp", "dice");
    r.pump_current_presentation("company[dice]");
    r.native_option(l, "camp", "drill");
    r.native_option(l, "camp", "call_off");
    r.native_option(l, "camp", "drill");
    r.tick_hours(l, 24);
    r.native_option(l, "camp", "report");
    r.native_option(l, "camp", "bat_plan_option");
    r.menu_option(l, "uw_battle_bat_plan", "drill");
    r.menu_option(l, "uw_battle_bat_plan", "edge");
    r.menu_option(l, "uw_battle_bat_plan", "leave");
    r.native_option(l, "camp", "bat_record_option");
    r.native_option(l, "camp", "to_drill_ground");
    r.menu_option(l, "uw_training_drill_ground", "march");
    r.menu_option(l, "uw_training_drill_ground", "back");
    r.native_option(l, "camp", "hud_open_chest");
    r.menu_option(l, "uw_hud_hud_pay_chest", "uw_hud_hud_pay_none");
    r.native_option(l, "camp", "quarters_camp");
    r.menu_option(l, "uw_hub_quarters", "uw_hub_ledger");
    r.pump_current_presentation("company[hub from camp]");
    r.menu_option(l, "uw_hub_quarters", "uw_hub_leave");

    // Battle mission: agents on the field (player, ally, enemy), start triggers,
    // kills, blows and falls; enough falls to drop morale below the wine/words gates.
    {
        use uw_sim::AgentState;
        r.vm.current_scene = Some(r.vm.resolve_name("scn_town_6_center"));
        r.vm.agents = vec![0, 1, 2];
        r.vm.agent_states.insert(
            0,
            AgentState { ally: true, non_player: false, team: 0, ..Default::default() },
        );
        r.vm.agent_states.insert(1, AgentState { ally: true, team: 0, ..Default::default() });
        r.vm.agent_states.insert(2, AgentState { ally: false, team: 1, ..Default::default() });
        for t in &l.mission_triggers {
            if matches!(&t.when, uw_core::TriggerWhen::Event(ev) if ev == "ti_before_mission_start" || ev == "ti_after_mission_start") {
                r.set_trigger_params(&[0, 1, 40, 5]);
                let label = match &t.when {
                    uw_core::TriggerWhen::Event(e) => e.as_str(),
                    _ => "",
                };
                r.guarded(&format!("company_mission[{label}]"), &t.conditions, &t.body);
            }
        }
        // Ally and enemy hits / kills.
        run_mission_event(&mut r, l, "ti_on_agent_hit", &[1, 0, 120, 5]);
        run_mission_event(&mut r, l, "ti_on_agent_killed_or_wounded", &[2, 0, 0, 0]);
        run_mission_event(&mut r, l, "ti_on_agent_killed_or_wounded", &[2, 0, 0, 0]);
        run_mission_event(&mut r, l, "ti_on_agent_killed_or_wounded", &[1, 0, 0, 0]);
        // Hero falls repeatedly: morale drops past 60 and 40 (wine/words gates).
        for _ in 0..30 {
            run_mission_event(&mut r, l, "ti_on_agent_killed_or_wounded", &[0, 2, 0, 0]);
            if r.vm.global("uw_company_morale") < 40_000 {
                break;
            }
        }
        // Mission frames with keys pressed (K opens the mission hub, V the battle cry).
        let has_frame = l.scripts.iter().any(|(name, _)| name == "uw_mission_frame");
        for frame in 0..120 {
            if frame == 10 || frame == 70 {
                r.press_all_keys();
            }
            if frame == 11 || frame == 71 {
                r.release_all_keys();
            }
            r.vm.advance_mission_ms(33);
            if has_frame && r.call(&format!("company_frame[{frame}]"), "uw_mission_frame", &[]).is_none() {
                break;
            }
            r.pump_current_presentation(&format!("company[mission_hub_{frame}]"));
        }
    }
    assert!(
        r.vm.global("uw_company_morale") < 40_000,
        "the hero's falls must drop morale below the wine/words gates: {}",
        r.vm.global("uw_company_morale")
    );
    r.native_option(l, "camp", "bat_plan_option");
    r.menu_option(l, "uw_battle_bat_plan", "words");
    r.menu_option(l, "uw_battle_bat_plan", "wine");
    r.menu_option(l, "uw_battle_bat_plan", "leave");

    // Story council: walk the rank gates through their low and high branches
    // (host setup: renown 200 for rank 1 after chapter one, 600 for rank 3
    // before chapter three).
    r.set_town("p_town_6");
    r.native_option(l, "town", "sty_council_banner");
    r.menu_enter(l, "uw_story_sty_council");
    r.menu_option(l, "uw_story_sty_council", "uw_story_sty_open_one");
    r.menu_option(l, "uw_story_sty_chapter_one", "uw_story_sty_pay");
    company_dialog_pass(&mut r, l); // stage 1, rank 0: "earn your name" lines
    r.vm.set_global("uw_company_renown", 200_000);
    company_dialog_pass(&mut r, l); // stage 1, rank 1: open-chapter-two lines
    r.menu_enter(l, "uw_economy_payroll");
    r.menu_option(l, "uw_economy_payroll", "uw_economy_advance");
    r.menu_option(l, "uw_economy_payroll", "uw_economy_leave");
    r.menu_enter(l, "uw_story_sty_council");
    r.menu_option(l, "uw_story_sty_council", "uw_story_sty_open_two");
    r.menu_option(l, "uw_story_sty_council", "uw_story_sty_read_journal");
    r.pump_current_presentation("company[journal]");
    r.menu_option(l, "uw_story_sty_chapter_two", "uw_story_sty_buy");
    r.tick_hours(l, 24 * 2);
    r.pump_current_presentation("company[letter]");
    company_dialog_pass(&mut r, l); // stage 2, rank 1: waiting-for-rank-three lines
    r.vm.set_global("uw_company_renown", 600_000);
    company_dialog_pass(&mut r, l); // stage 2, rank 3: the last road is open
    r.menu_enter(l, "uw_story_sty_council");
    r.menu_option(l, "uw_story_sty_council", "uw_story_sty_open_three");
    r.menu_option(l, "uw_story_sty_council", "uw_story_sty_leave_council");
    r.menu_option(l, "uw_story_sty_chapter_three", "uw_story_sty_mend");

    // Training ground functions: finish a flag course and an archery run so the
    // arena master's `runs > 0` line opens, then reset the ledger.
    for name in [
        "uw_training_start_course",
        "uw_training_finish_course",
        "uw_training_start_shoot",
        "uw_training_finish_shoot",
    ] {
        if l.scripts.iter().any(|(n, _)| n == name) {
            r.call(&format!("company[{name}]"), name, &[]);
        }
    }
    r.pump_current_presentation("company[training_finish]");

    // World: rumours, almanac, town round, village aid; wait for a merchant offer.
    for _ in 0..3 {
        r.native_option(l, "town", "wld_town_rumors");
        r.native_option(l, "town", "wld_town_round");
    }
    r.native_option(l, "town", "quarters_town");
    r.menu_option(l, "uw_hub_quarters", "uw_hub_ledger");
    r.pump_current_presentation("company[hub town]");
    r.native_option(l, "camp", "wld_open_almanac");
    r.menu_option(l, "uw_world_wld_almanac", "uw_world_wld_read_rumors");
    r.menu_option(l, "uw_world_wld_almanac", "uw_world_wld_word");
    for _ in 0..80 {
        if r.vm.global("uw_world_wld_contract_open") != 0 {
            break;
        }
        r.tick_hours(l, 12);
        r.pump_current_presentation("company[world_card]");
    }
    assert_ne!(r.vm.global("uw_world_wld_contract_open"), 0, "a merchant event must open the road offer");
    r.native_option(l, "camp", "wld_open_almanac");
    r.menu_option(l, "uw_world_wld_almanac", "uw_world_wld_deliver");
    r.menu_option(l, "uw_world_wld_almanac", "uw_world_wld_close_book");

    // Camp tales now with several stacks (old captain + sergeants) and dialog
    // pass at rank 3 with the lord hint and the finished training runs.
    r.native_option(l, "camp", "tales");
    company_dialog_pass(&mut r, l);
    // An empty purse on a pay day (host truth) makes the unpaid line available.
    r.vm.troop_gold.insert(0, 0);
    r.tick_hours(l, 24);
    company_dialog_pass(&mut r, l);
    r.pump_current_presentation("company[final]");
    r
}

/// Second story branch: burn the mill, lift the banner at night, sell it.
fn company_alt_ending(ex: &Example) -> Runner {
    let l = &ex.lowered;
    let mut r = boot("company", ex);
    r.set_town("p_town_6");
    let lord = r.vm.resolve_name("trp_kingdom_1_lord");
    let occupation_slot = r.vm.resolve_name("slot_troop_occupation");
    let hero_occupation = r.vm.resolve_name("slto_kingdom_hero");
    r.vm.set_slot(SlotSpace::Troop, lord, occupation_slot, hero_occupation);
    r.vm.set_global("g_talk_troop", lord);
    company_dialog_pass(&mut r, l);
    r.vm.set_global("uw_company_renown", 600_000);
    r.native_option(l, "town", "sty_council_banner");
    r.menu_enter(l, "uw_story_sty_council");
    r.menu_option(l, "uw_story_sty_council", "uw_story_sty_open_one");
    r.menu_option(l, "uw_story_sty_chapter_one", "uw_story_sty_burn");
    r.menu_option(l, "uw_story_sty_chapter_one", "uw_story_sty_leave_one");
    company_dialog_pass(&mut r, l);
    r.menu_enter(l, "uw_story_sty_council");
    r.menu_option(l, "uw_story_sty_council", "uw_story_sty_open_two");
    r.menu_option(l, "uw_story_sty_chapter_two", "uw_story_sty_night");
    r.menu_option(l, "uw_story_sty_chapter_two", "uw_story_sty_leave_two");
    r.tick_hours(l, 24 * 2);
    r.pump_current_presentation("company[alt_letter]");
    r.menu_enter(l, "uw_story_sty_council");
    r.menu_option(l, "uw_story_sty_council", "uw_story_sty_open_three");
    r.menu_option(l, "uw_story_sty_chapter_three", "uw_story_sty_sell");
    r.menu_option(l, "uw_story_sty_chapter_three", "uw_story_sty_leave_three");
    company_dialog_pass(&mut r, l);
    r.pump_current_presentation("company[alt_ending]");
    r
}

#[test]
fn company_runs_end_to_end() {
    let Some(ex) = load_example("company") else { return };
    let sweep_r = sweep("company", &ex);
    let sweep_summary = finish_sweep("company", &sweep_r);
    let r = company_playthrough(&ex);
    assert!(
        r.failures.is_empty(),
        "company playthrough failures ({}):\n{}",
        r.failures.len(),
        r.failures.join("\n")
    );
    let state = |name: &str| r.vm.global(name) / 1000;
    assert_eq!(state("uw_story_stage"), 3, "all three chapters closed");
    assert_eq!(state("uw_story_ending"), 1, "mended banner ending");
    assert_eq!(state("uw_story_met"), 1, "Berengar met at the tavern");
    assert_eq!(state("uw_training_runs"), 2, "flag course and archery run finished");
    assert_eq!(state("uw_contracts_con_active"), 0, "no contract left open");
    assert_eq!(state("uw_economy_unpaid"), 1, "empty-purse pay day marked unpaid");
    let no_guards: Vec<&String> = r
        .conditions_false
        .iter()
        .filter(|label| !r.bodies_run.contains(*label))
        .collect();
    // Only the other ending's tavern line can stay false in this branch; the
    // alternate-ending run below executes it.
    for label in &no_guards {
        assert!(
            label.contains("company_dialog"),
            "non-dialog guard never true in the first branch: {label}"
        );
    }

    let alt = company_alt_ending(&ex);
    assert!(
        alt.failures.is_empty(),
        "company alt playthrough failures ({}):\n{}",
        alt.failures.len(),
        alt.failures.join("\n")
    );
    assert_eq!(alt.vm.global("uw_story_stage") / 1000, 3);
    assert_eq!(alt.vm.global("uw_story_ending") / 1000, 2, "sold banner ending");
    let alt_missed: Vec<&String> = alt
        .conditions_false
        .iter()
        .filter(|label| !alt.bodies_run.contains(*label))
        .collect();
    // The ending-specific tavern line missed by one branch is exercised by the other.
    for label in &no_guards {
        assert!(alt.bodies_run.contains(*label), "alt branch must exercise {label}");
    }
    for label in &alt_missed {
        assert!(
            label.contains("company_dialog") || label.contains("sty_"),
            "unexpected false guard in alt branch: {label}"
        );
    }
    let ending_line_missed = no_guards.len();
    println!(
        "company lowering: {}\n{sweep_summary}\ncompany playthrough: {} blocks exercised, {} steps, {} failures, {ending_line_missed} ending-only guard(s) left for alt\ncompany alt ending: {} blocks exercised, {} steps, {} failures, ending=2",
        lowering_shape(&ex.lowered),
        r.bodies_run.len(),
        r.vm.steps,
        r.failures.len(),
        alt.bodies_run.len(),
        alt.vm.steps,
        alt.failures.len()
    );
}

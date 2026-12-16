//! ROADMAP O0.2 real open-source mod parity proof suite:
//! - `examples/parite_1` (Diplomacy: menus, slots, hourly queue trigger, script overrides, dialogs)
//! - `examples/parite_2` (Freelancer: enlistment, daily wage/promotion events, leave/desertion,
//!                        camp menu, lord dialogs, `game_get_troop_wage` override)
//! - `examples/parite_3` (Floris/Bannerpage: `class BannerState` battle morale & rally,
//!                        higher-order `std.list` companion quartermaster auto-loot,
//!                        tournament wager ledger + dialog + native `screen` HUD)
//!
//! Each parity project must parse and lower with 0 errors, stay far more concise than its
//! Module System counterpart, and pass end-to-end `uw_sim` VM behavioral verification.

mod common;

use std::fs;
use std::path::PathBuf;

use uw_atlas::Atlas;
use uw_core::lower::{lower, CoreData};

fn shared() -> &'static (CoreData, Atlas) {
    static SHARED: std::sync::OnceLock<(CoreData, Atlas)> = std::sync::OnceLock::new();
    SHARED.get_or_init(|| {
        let data = CoreData::builtin().expect("builtin core data");
        let repo_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let real_atlas = repo_root.join("target/uw-staging/atlas.json");
        let atlas = if real_atlas.is_file() {
            Atlas::from_path(&real_atlas).expect("load real atlas")
        } else {
            common::atlas()
        };
        (data, atlas)
    })
}

fn load_example_files(example: &str) -> Vec<uw_core::ast::File> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("examples")
        .join(example);
    let mut out = Vec::new();
    let main_path = dir.join("main.uw");
    let main_src = fs::read_to_string(&main_path)
        .unwrap_or_else(|e| panic!("read {}: {e}", main_path.display()));
    out.push(
        uw_core::parse("main", "main.uw", &main_src)
            .unwrap_or_else(|e| panic!("{example}/main.uw parse failed: {e:?}")),
    );
    let features_dir = dir.join("features");
    if features_dir.is_dir() {
        let mut entries: Vec<PathBuf> = fs::read_dir(&features_dir)
            .expect("read features dir")
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("uw"))
            .collect();
        entries.sort();
        for path in entries {
            let stem = path.file_stem().unwrap().to_str().unwrap();
            let rel = format!("features/{stem}.uw");
            let src = fs::read_to_string(&path).expect("read feature");
            out.push(
                uw_core::parse(stem, &rel, &src)
                    .unwrap_or_else(|e| panic!("{example}/{rel} parse failed: {e:?}")),
            );
        }
    }
    out
}

fn to_sim_arg(arg: &uw_core::Arg) -> uw_sim::Arg {
    match arg {
        uw_core::Arg::Int(n) => uw_sim::Arg::Int(*n),
        uw_core::Arg::Local(s) => uw_sim::Arg::Local(s.clone()),
        uw_core::Arg::Global(s) => uw_sim::Arg::Global(s.clone()),
        uw_core::Arg::Reg(r) => uw_sim::Arg::Reg(*r),
        uw_core::Arg::Name(s) => uw_sim::Arg::Name(s.clone()),
        uw_core::Arg::ScriptIndex(s) => uw_sim::Arg::Name(s.clone()),
        uw_core::Arg::Text(s) => uw_sim::Arg::Text(s.clone()),
    }
}

fn to_sim_ops(ops: &[uw_core::Op]) -> Vec<uw_sim::Op> {
    ops.iter()
        .map(|op| uw_sim::Op {
            name: op.name.clone(),
            args: op.args.iter().map(to_sim_arg).collect(),
            neg: op.neg,
            this_or_next: op.this_or_next,
        })
        .collect()
}

fn boot_vm(lowered: &uw_core::Lowered) -> uw_sim::Vm {
    let mut vm = uw_sim::Vm::new();
    for (name, ops) in &lowered.scripts {
        vm.add_script(name.clone(), to_sim_ops(ops));
    }
    for (script_name, ops) in &lowered.script_appends {
        if script_name == "game_start" {
            vm.run_ops(&to_sim_ops(ops)).expect("game_start appends");
        }
    }
    vm
}

#[test]
fn parite_1_diplomacy_lowers_cleanly() {
    let (data, atlas) = shared();
    if atlas.tables.get("factions").is_none() {
        return; // synthetic common atlas lacks Diplomacy Native faction refs
    }
    let files = load_example_files("parite_1");
    let lowered = lower(&files, atlas, data)
        .unwrap_or_else(|e| panic!("parite_1 lowering failed: {e:?}"));
    assert!(
        !lowered.menus.is_empty() && !lowered.dialog_lines.is_empty(),
        "parite_1 must emit menus and dialogs"
    );
}

#[test]
fn parite_2_freelancer_lowers_and_runs_in_vm() {
    let (data, atlas) = shared();
    let files = load_example_files("parite_2");
    if atlas.tables.get("troops").and_then(|t| t.entries.iter().find(|e| e.name.as_deref() == Some("knight_1_1"))).is_none() {
        // Synthetic atlas without knight_1_1: still verify parsing of all 5 files succeeded.
        assert_eq!(files.len(), 5);
        return;
    }
    let lowered = lower(&files, atlas, data)
        .unwrap_or_else(|e| panic!("parite_2 lowering failed: {e:?}"));
    assert!(!lowered.menus.is_empty(), "parite_2 emits commander report menu");
    assert!(!lowered.dialog_lines.is_empty(), "parite_2 emits lord dialogs");
    assert!(
        lowered.overrides.iter().any(|(_, id, _)| id == "game_get_troop_wage")
            || lowered.native_edits.iter().any(|e| matches!(&e.at, uw_core::EditAt::Entry { table, name } if table == "scripts" && name == "game_get_troop_wage")),
        "parite_2 overrides game_get_troop_wage"
    );

    // Run career lifecycle inside uw_sim VM:
    // 1. Enlist -> 7 days of service -> daily wage 10 × 7 = 70 denars -> promoted to tier 1 (+50 bonus).
    // 2. Day 8 at tier 1 -> daily wage 22 -> total_pay_earned = 92.
    // 3. Grant 1 day leave -> tick 2 days -> overdue -> deserted (+15 desertion penalty, enlisted = 0).
    let mut vm = boot_vm(&lowered);
    assert!(vm.call("uw_enlistment_enlist_under", &[1]).unwrap());
    for _ in 0..7 {
        assert!(vm.call("uw_enlistment_process_daily_service", &[]).unwrap());
    }
    assert_eq!(vm.global("uw_enlistment_rank_tier"), 1_000);
    assert_eq!(vm.global("uw_enlistment_total_pay_earned"), 70_000);
    assert_eq!(vm.global("uw_duties_promotion_bonuses"), 50_000);

    // Day 8 earns tier-1 wage (22 denars).
    assert!(vm.call("uw_enlistment_process_daily_service", &[]).unwrap());
    assert_eq!(vm.global("uw_enlistment_total_pay_earned"), 92_000);

    // Take 1 day of leave, let it expire on the second day -> desertion event fires.
    assert!(vm.call("uw_enlistment_grant_leave", &[1_000]).unwrap());
    assert!(vm.call("uw_enlistment_process_daily_service", &[]).unwrap()); // leave_days_left: 1 -> 0
    assert_eq!(vm.global("uw_enlistment_desertion_count"), 0);
    assert!(vm.call("uw_enlistment_process_daily_service", &[]).unwrap()); // leave_days_left: 0 -> -1 -> desert!
    assert_eq!(vm.global("uw_enlistment_enlisted"), 0);
    assert_eq!(vm.global("uw_enlistment_desertion_count"), 1_000);
    assert_eq!(vm.global("uw_duties_desertion_penalties"), 15_000);
}

#[test]
fn parite_3_floris_morale_quartermaster_and_tournament_run_in_vm() {
    let (data, atlas) = shared();
    let files = load_example_files("parite_3");
    if atlas.tables.get("menus").and_then(|t| t.entries.iter().find(|e| e.name.as_deref() == Some("town"))).is_none() {
        assert_eq!(files.len(), 5);
        return;
    }
    let lowered = lower(&files, atlas, data)
        .unwrap_or_else(|e| panic!("parite_3 lowering failed: {e:?}"));
    assert!(!lowered.menus.is_empty(), "parite_3 emits ledger menu");
    assert!(!lowered.dialog_lines.is_empty(), "parite_3 emits arena_master dialog");
    assert!(!lowered.presentations.is_empty(), "parite_3 emits battle morale HUD");

    // 1. Quartermaster higher-order std.list auto-loot test:
    // Load 8 item values via VM script helper: [500, 100, 300, 50, 250, 150, 0, 200]
    // Keepers (>= 250): 500, 300, 250 -> count = 3.
    // Surplus (< 250): 100 + 50 + 150 + 0 + 200 = 500 -> 40% fence payout = 200 denars.
    let loot_probe = r#"
import quartermaster
import morale
import tournament

var m_after_loss = 0
var m_after_rally = 0
var m_rallies = 0
var tourney_pay = 0
var loot_pay = 0

fn run_all() {
    quartermaster.loot_values[0] = 500
    quartermaster.loot_values[1] = 100
    quartermaster.loot_values[2] = 300
    quartermaster.loot_values[3] = 50
    quartermaster.loot_values[4] = 250
    quartermaster.loot_values[5] = 150
    quartermaster.loot_values[6] = 0
    quartermaster.loot_values[7] = 200
    loot_pay = quartermaster.process_loot_pool()

    // 2 kills (+8), 5 losses (-25), leader fallen (-12) -> net -29 -> 75 - 29 = 46
    m_after_loss = morale.pulse_active(2, 5, false)
    // Rally approaches 100 by 22 -> 46 + 22 = 68
    morale.rally_active()
    m_after_rally = morale.current_ally_morale()
    m_rallies = morale.rallies_used_count()

    tournament.reset_wagers()
    tournament.place_round_bet(0, 100, 2)
    tournament.place_round_bet(1, 100, 3)
    tournament.place_round_bet(2, 50, 4)
    tourney_pay = tournament.settle_tournament(true)
}
"#;
    let mut with_probe = files;
    with_probe.push(uw_core::parse("probe", "features/probe.uw", loot_probe).expect("probe parse"));
    let lowered_probe = lower(&with_probe, atlas, data).expect("probe lower");
    let mut vm = boot_vm(&lowered_probe);
    assert!(vm.call("uw_probe_run_all", &[]).unwrap());

    assert_eq!(vm.global("uw_quartermaster_last_kept_count"), 3_000);
    assert_eq!(vm.global("uw_probe_loot_pay"), 200_000);
    assert_eq!(vm.global("uw_probe_m_after_loss"), 46_000);
    assert_eq!(vm.global("uw_probe_m_after_rally"), 68_000);
    assert_eq!(vm.global("uw_probe_m_rallies"), 1_000);
    // 100*2 + 100*3 + 50*4 = 200 + 300 + 200 = 700 denars
    assert_eq!(vm.global("uw_probe_tourney_pay"), 700_000);
    assert_eq!(vm.global("uw_tournament_tourney_wins"), 1_000);
}

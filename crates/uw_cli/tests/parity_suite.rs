//! K05 / parity suite 4: `examples/parite_4` ("Kalradya Divanı" — The Divan of Calradia),
//! a pure-UW diplomacy layer (K04). The example is kept in the continuous test gate at four
//! levels:
//! 1. layout and committed locks (files, slot numbers, flow fid, native fingerprint);
//! 2. `uw check` through the real CLI (clean, and it leaves the example untouched);
//! 3. lowering through `uw_core` against the stripped kit atlas: the menus, options, dialogs,
//!    flow/trigger schedule, settings scripts and the key treaty/tribute/envoy operations;
//! 4. a `uw_sim` VM probe that runs the shipped code end to end: campaign seed, treaty ladder
//!    effects, war/truce, condolences, tribute both ways with its casus belli, envoy dispatch
//!    and resolution, the notice queue, border incidents and the AI toggle.
//!
//! Plus one `#[ignore]` heavy test (run with `-- --ignored`) that makes a temp copy of the
//! example, runs a full kit build and checks the 32 output tables, key produced records and
//! that all six locks stayed unchanged. It needs the real kit, atlas and Python 2.7 and skips
//! itself with a note when they are missing (same pattern as `native_lock_build.rs`).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use uw_atlas::Atlas;
use uw_core::ast::Clock;
use uw_core::flows_lock::FlowsLock;
use uw_core::lower::{lower_locked, CoreData};
use uw_core::native_lock::NativeLock;
use uw_core::slots::SlotLock;
use uw_core::{Arg, Lowered, Menu, MenuOpt, Op, OptionPlace};

/// The stripped kit atlas the crate's other CLI tests use (`uw check` needs one).
const ATLAS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../uw_core/tests/fixtures/atlas_kit.json");

const FEATURES: [&str; 7] = ["ai", "court", "dialog", "envoys", "notices", "state", "treaties"];
/// Source import order of `main.uw` (not alphabetical).
const MAIN_IMPORTS: [&str; 7] = ["state", "treaties", "notices", "envoys", "ai", "court", "dialog"];
const LOCKS: [&str; 6] = ["base.lock", "flows.lock", "native.lock", "quick_strings.lock", "slots.lock", "variables.lock"];

/// The example folder, canonicalized and without Windows' `\\?\` long-path prefix.
fn example() -> PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/parite_4")
        .canonicalize()
        .expect("examples/parite_4 exists");
    match dir.to_str().and_then(|s| s.strip_prefix(r"\\?\")) {
        Some(plain) => PathBuf::from(plain),
        None => dir,
    }
}

fn repo() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").canonicalize().expect("the repository root");
    // Windows' `\\?\C:\…` form confuses the kit's Python: keep the plain path.
    match root.to_str().and_then(|s| s.strip_prefix(r"\\?\")) {
        Some(plain) => PathBuf::from(plain),
        None => root,
    }
}

fn read(dir: &Path, rel: &str) -> String {
    let path = dir.join(rel);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn normalize(text: &str) -> String {
    text.replace("\r\n", "\n")
}

/// Runs `uw` with the given arguments and no stdin, returning success, stdout and stderr.
fn uw(args: &[&str]) -> (bool, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_uw"))
        .args(args)
        .stdin(Stdio::null())
        .output()
        .expect("uw runs");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

/// Parses `main.uw` and every `features/*.uw` the way the build does (`main` plus feature stems).
fn load_files(dir: &Path) -> Vec<uw_core::ast::File> {
    let main_src = read(dir, "main.uw");
    let mut out = vec![uw_core::parse("main", "main.uw", &main_src).unwrap_or_else(|e| panic!("main.uw: {e:?}"))];
    let mut entries: Vec<PathBuf> = fs::read_dir(dir.join("features"))
        .expect("features dir")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("uw"))
        .collect();
    entries.sort();
    for path in entries {
        let stem = path.file_stem().unwrap().to_str().unwrap();
        let rel = format!("features/{stem}.uw");
        let src = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        out.push(uw_core::parse(stem, &rel, &src).unwrap_or_else(|e| panic!("{rel}: {e:?}")));
    }
    out
}

fn atlas() -> Atlas {
    Atlas::from_path(ATLAS).expect("the stripped kit atlas loads")
}

fn lower(dir: &Path, extra: Option<(&str, &str)>, lock: &SlotLock) -> Lowered {
    let mut files = load_files(dir);
    if let Some((feature, src)) = extra {
        files.push(uw_core::parse(feature, &format!("features/{feature}.uw"), src).unwrap_or_else(|e| panic!("{feature}: {e:?}")));
    }
    let data = CoreData::builtin().expect("the committed core data is valid");
    lower_locked(&files, &atlas(), &data, lock).unwrap_or_else(|errors| panic!("lowering failed: {errors:?}"))
}

fn menu<'a>(lowered: &'a Lowered, name: &str) -> &'a Menu {
    lowered
        .menus
        .iter()
        .find(|m| m.name == name)
        .unwrap_or_else(|| panic!("missing menu {name}; have {:?}", lowered.menus.iter().map(|m| &m.name).collect::<Vec<_>>()))
}

fn ops_of<'a>(lowered: &'a Lowered, name: &str) -> &'a [Op] {
    lowered
        .scripts
        .iter()
        .find(|(n, _)| n == name)
        .map(|(_, ops)| ops.as_slice())
        .unwrap_or_else(|| panic!("missing script {name}"))
}

fn ints(op: &Op) -> Vec<i64> {
    op.args
        .iter()
        .filter_map(|a| match a {
            Arg::Int(n) => Some(*n),
            _ => None,
        })
        .collect()
}

fn has_op(ops: &[Op], name: &str, expected_ints: &[i64]) -> bool {
    ops.iter().any(|op| op.name == name && ints(op) == expected_ints)
}

fn has_call(ops: &[Op], script: &str) -> bool {
    ops.iter().any(|op| {
        op.name == "call_script" && matches!(op.args.first(), Some(Arg::Name(n)) if n.strip_prefix("script_").unwrap_or(n) == script)
    })
}

fn has_call_with_ints(ops: &[Op], script: &str, expected_ints: &[i64]) -> bool {
    ops.iter().any(|op| {
        op.name == "call_script"
            && matches!(op.args.first(), Some(Arg::Name(n)) if n.strip_prefix("script_").unwrap_or(n) == script)
            && ints(op) == expected_ints
    })
}

#[test]
fn parite_4_example_layout_and_locks_are_intact() {
    let dir = example();

    // Source layout: main plus the seven feature files, exactly the expected line budget.
    let mut features: Vec<String> = fs::read_dir(dir.join("features"))
        .expect("features dir")
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".uw"))
        .collect();
    features.sort();
    let expected: Vec<String> = FEATURES.iter().map(|f| format!("{f}.uw")).collect();
    assert_eq!(features, expected, "feature files drifted");
    let main = read(&dir, "main.uw");
    let imports: Vec<&str> = main.lines().filter(|l| l.starts_with("import ")).collect();
    assert_eq!(imports, MAIN_IMPORTS.iter().map(|f| format!("import {f}")).collect::<Vec<_>>(), "main.uw imports drifted");
    let total_lines = main.lines().count()
        + FEATURES
            .iter()
            .map(|f| read(&dir, &format!("features/{f}.uw")).lines().count())
            .sum::<usize>();
    assert_eq!(total_lines, 1646, "the Kalradya Divanı example is 1,646 lines of UW (comments included)");

    // Every lock file is present.
    for lock in LOCKS {
        assert!(dir.join(lock).is_file(), "missing lock file {lock}");
    }
    assert!(normalize(&read(&dir, "base.lock")).contains("base = \"native\""), "base.lock must stay on Native");

    // slots.lock: the eight player-facing faction fields stay at 185..=192 and the classes keep
    // their locked store columns; nothing was renumbered.
    let slots_text = read(&dir, "slots.lock");
    let slots = SlotLock::parse(&slots_text).unwrap_or_else(|e| panic!("slots.lock: {e}"));
    let expected_faction = BTreeMap::from([
        ("divan_courier_cd", 192),
        ("divan_mourning", 189),
        ("divan_pact", 186),
        ("divan_pact_days", 187),
        ("divan_tribute_in", 190),
        ("divan_tribute_out", 191),
        ("divan_trust", 185),
        ("divan_war_days", 188),
    ]);
    let faction: BTreeMap<&str, i64> = slots.fields().filter(|(kind, _, _)| *kind == "faction").map(|(_, name, n)| (name, n)).collect();
    assert_eq!(faction, expected_faction, "faction.divan_* slot numbers changed");
    for (kind, name, number) in [
        ("troop", "uwclass_state_10DivanWorld__alive", 612),
        ("troop", "uwclass_state_10DivanWorld_trust", 464),
        ("troop", "uwclass_state_10DivanWorld_pact", 501),
        ("troop", "uwclass_state_10DivanWorld_days", 538),
        ("troop", "uwclass_state_10DivanWorld_fatigue", 575),
        ("troop", "uwclass_notices_11NoticeQueue__alive", 648),
        ("troop", "uwclass_notices_11NoticeQueue_menus", 614),
        ("troop", "uwclass_notices_11NoticeQueue_actors", 631),
        ("new_troops", "uwstore", 0),
        ("new_troops", "uwtext_envoys_envoy_report", 1),
        ("new_troops", "uwtext_court_divan_relation", 2),
        ("new_troops", "uwtext_court_divan_note", 3),
    ] {
        assert_eq!(slots.get(kind, name), Some(number), "slot lock drifted for {kind}.{name}");
    }
    for feature in FEATURES {
        assert_eq!(slots.module(&format!("features/{feature}.uw")), Some(feature), "modules map for {feature}");
    }

    // flows.lock: one waiting flow, fid 1, generation 1, pinned shape fingerprint.
    let flows = FlowsLock::parse(&read(&dir, "flows.lock")).unwrap_or_else(|e| panic!("flows.lock: {e}"));
    let flow_entries: Vec<_> = flows.entries().collect();
    assert_eq!(flow_entries.len(), 1, "flows.lock entries: {flow_entries:?}");
    let (feature, name, flow) = flow_entries[0];
    assert_eq!((feature, name), ("envoys", "envoy_courier"));
    assert_eq!((flow.fid, flow.r#gen, flow.retired), (1, 1, false), "envoy_courier flow lock");
    assert_eq!(flow.fingerprint, "f5465bff3934cb15", "envoy_courier shape fingerprint");
    assert_eq!(flow.copies, 1, "single-copy envoy flow");

    // native.lock: the only changed Native entry is the game_start append.
    let native = NativeLock::parse(&read(&dir, "native.lock")).unwrap_or_else(|e| panic!("native.lock: {e}"));
    let native_entries: Vec<_> = native.entries().collect();
    assert_eq!(native_entries.len(), 1, "native.lock entries: {native_entries:?}");
    let (table, id, locked) = native_entries[0];
    assert_eq!((table, id), ("scripts", "game_start"));
    assert_eq!(locked.fingerprint, "2e01384c5556f60f00227ce1dbc6af4fb6fcc21c");
    assert!(!locked.unused, "game_start lock must stay active");

    // variables.lock and quick_strings.lock carry the expected counts and the Divan's globals.
    let variables = read(&dir, "variables.lock");
    assert_eq!(variables.lines().count(), 1292, "variables.lock line count");
    for global in [
        "uw_state_world",
        "uw_state_world_ready",
        "uw_state_today",
        "uw_treaties_wars_declared",
        "uw_treaties_condolence_courts",
        "uw_notices_notice_count",
        "uw_envoys_envoy_active",
        "uw_envoys_envoy_courier__state",
        "uw_ai_campaign_ready",
        "uw_ai_ai_enabled_opt",
    ] {
        assert!(variables.lines().any(|l| l == global), "variables.lock missing {global}");
    }
    let quick = read(&dir, "quick_strings.lock");
    assert_eq!(quick.lines().count(), 773, "quick_strings.lock line count");
    assert_eq!(quick.lines().next(), Some("772"), "quick_strings.lock count header");
    assert!(quick.contains("The_Divan_of_Calradia_opens."), "quick_strings.lock lost the campaign opening text");
}

#[test]
fn parite_4_passes_uw_check_cleanly_and_leaves_the_example_untouched() {
    let dir = example();
    let before: Vec<(String, Vec<u8>)> = LOCKS
        .iter()
        .map(|name| (name.to_string(), fs::read(dir.join(name)).expect("read lock")))
        .collect();
    let dir_text = dir.to_str().expect("example path is UTF-8");
    let (ok, stdout, stderr) = uw(&["check", dir_text, "--atlas", ATLAS]);
    assert!(ok, "uw check examples/parite_4 failed:\nstdout:\n{stdout}\nstderr:\n{stderr}");
    assert!(stdout.contains("ok: no errors"), "check summary:\nstdout:\n{stdout}\nstderr:\n{stderr}");
    assert!(!stdout.contains("warning"), "check must stay warning-free:\n{stdout}");
    assert!(!stderr.to_lowercase().contains("error"), "check stderr:\n{stderr}");
    assert!(!stderr.to_lowercase().contains("warning"), "check stderr:\n{stderr}");
    for (name, bytes) in before {
        let after = fs::read(dir.join(&name)).expect("read lock after check");
        assert_eq!(after, bytes, "uw check modified {name}");
    }
}

#[test]
fn parite_4_lowers_to_the_expected_diplomacy_records() {
    let dir = example();
    let lock = SlotLock::parse(&read(&dir, "slots.lock")).expect("slots.lock parses");
    let lowered = lower(&dir, None, &lock);
    assert!(lowered.warnings.is_empty(), "lowering warnings: {:?}", lowered.warnings);
    assert!(lowered.overrides.is_empty(), "no Native script override is expected");
    assert!(lowered.native_edits.is_empty(), "no Native record edit is expected");
    assert_eq!(
        normalize(&lowered.slot_lock.to_text()),
        normalize(&read(&dir, "slots.lock")),
        "lowering with the committed slots.lock must reproduce it unchanged"
    );
    assert_eq!(
        lowered.appended,
        vec![
            ("troops".to_string(), "uwstore".to_string()),
            ("troops".to_string(), "uwtext_envoys_envoy_report".to_string()),
            ("troops".to_string(), "uwtext_court_divan_relation".to_string()),
            ("troops".to_string(), "uwtext_court_divan_note".to_string()),
        ],
        "unexpected appended records"
    );

    // Menus: five Divan menus plus the three royal letters and the envoy report.
    let mut names: Vec<&str> = lowered.menus.iter().map(|m| m.name.as_str()).collect();
    names.sort_unstable();
    assert_eq!(
        names,
        [
            "uw_court_divan_council",
            "uw_court_divan_kingdom",
            "uw_court_divan_ledger",
            "uw_court_divan_preferences",
            "uw_envoys_divan_envoy_report",
            "uw_notices_divan_demand_tribute",
            "uw_notices_divan_offer_alliance",
            "uw_notices_divan_offer_truce",
        ],
        "lowered menus drifted"
    );

    let council = menu(&lowered, "uw_court_divan_council");
    assert_eq!(
        council.options.iter().map(|o| o.id.as_str()).collect::<Vec<_>>(),
        [
            "uw_court_audience_0",
            "uw_court_audience_1",
            "uw_court_audience_2",
            "uw_court_audience_3",
            "uw_court_audience_4",
            "uw_court_audience_5",
            "uw_court_ledger",
            "uw_court_leave",
        ],
        "divan_council options"
    );
    assert!(council.options.iter().all(|o| !o.consequence.is_empty()), "every council option must act");

    // Audience desk: eight envoy missions, each guarded by `when` and calling dispatch_envoy with
    // its mission number (constants are fixed-point x1000 in lowered calls), plus the back option.
    let kingdom = menu(&lowered, "uw_court_divan_kingdom");
    let mission_options = [
        ("uw_court_improve", 0),
        ("uw_court_truce", 1_000),
        ("uw_court_trade", 2_000),
        ("uw_court_defense", 3_000),
        ("uw_court_alliance", 4_000),
        ("uw_court_demand_tribute", 5_000),
        ("uw_court_offer_tribute", 6_000),
        ("uw_court_condolence", 7_000),
        ("uw_court_back", -1),
    ];
    assert_eq!(
        kingdom.options.iter().map(|o| o.id.as_str()).collect::<Vec<_>>(),
        mission_options.iter().map(|(id, _)| *id).collect::<Vec<_>>(),
        "divan_kingdom options"
    );
    for (opt, (id, mission)) in kingdom.options.iter().zip(mission_options) {
        assert!(!opt.consequence.is_empty(), "{id}: empty consequence");
        if mission < 0 {
            continue;
        }
        assert!(!opt.condition.is_empty(), "{id}: envoy mission must be guarded by available()");
        assert!(
            has_call_with_ints(&opt.consequence, "uw_envoys_dispatch_envoy", &[mission]),
            "{id}: consequence must call dispatch_envoy with mission {mission}; ops: {:?}",
            opt.consequence
        );
    }

    let ledger = menu(&lowered, "uw_court_divan_ledger");
    let board = ledger.options.iter().find(|o| o.id == "uw_court_board").expect("ledger board option");
    assert!(has_call(&board.consequence, "uw_court_read_world_board"), "ledger board reads all 15 pairs");
    let prefs = menu(&lowered, "uw_court_divan_preferences");
    let toggle = prefs.options.iter().find(|o| o.id == "uw_court_toggle_ai").expect("toggle option");
    assert!(has_call(&toggle.consequence, "uw_ai_toggle_ai"), "preferences toggle calls ai.toggle_ai");

    // Three royal letters: locked menu flags, the letter text and accept/refuse actions.
    for (name, accept, reject, prompt) in [
        ("uw_notices_divan_offer_alliance", "uw_treaties_player_accept_alliance", "uw_treaties_player_reject_alliance", "Do you accept?"),
        ("uw_notices_divan_offer_truce", "uw_treaties_player_accept_truce", "uw_treaties_player_reject_truce", "Do you accept?"),
        ("uw_notices_divan_demand_tribute", "uw_treaties_player_accept_tribute_demand", "uw_treaties_player_reject_tribute_demand", "Do you submit?"),
    ] {
        let letter = menu(&lowered, name);
        assert_ne!(letter.flags, 0, "{name}: letter menus disable keys and set their colour");
        assert!(letter.text.contains("ROYAL"), "{name}: letter text: {}", letter.text);
        assert!(letter.text.contains(prompt), "{name}: letter text: {}", letter.text);
        assert_eq!(letter.options.len(), 2, "{name}: accept and decline/refuse");
        assert!(has_call(&letter.options[0].consequence, accept), "{name}: accept calls {accept}");
        assert!(has_call(&letter.options[1].consequence, reject), "{name}: reject calls {reject}");
    }
    let report = menu(&lowered, "uw_envoys_divan_envoy_report");
    assert!(report.text.starts_with("A COURIER FROM THE DIVAN"), "report text: {}", report.text);
    assert!(!report.options.is_empty() && report.options[0].id == "uw_envoys_continue", "report continue option");

    // Town and camp extensions: one option each, at the end, with their exact labels.
    assert_eq!(lowered.menu_options.len(), 2, "menu_options: {:?}", lowered.menu_options);
    let ext = |menu_name: &str| -> &MenuOpt {
        lowered
            .menu_options
            .iter()
            .find(|(m, _)| m == menu_name)
            .map(|(_, o)| o)
            .unwrap_or_else(|| panic!("no extension for menu {menu_name}"))
    };
    let town = ext("town");
    assert!(town.id.ends_with("divan_council"), "town extension id: {}", town.id);
    assert_eq!(town.text, "Visit the Divan (diplomacy)");
    assert_eq!(town.place, OptionPlace::End);
    assert!(!town.consequence.is_empty(), "town option jumps to the Divan");
    let camp = ext("camp");
    assert!(camp.id.ends_with("divan_preferences"), "camp extension id: {}", camp.id);
    assert_eq!(camp.text, "Divan: realm preferences");
    assert_eq!(camp.place, OptionPlace::End);
    assert!(!camp.consequence.is_empty(), "camp option jumps to the preferences menu");

    // Dialogs: the lord's envoy question and the arena master's tavern rumour.
    assert_eq!(lowered.dialog_lines.len(), 4, "dialog lines: {:?}", lowered.dialog_lines);
    let find_line = |player: bool, from: &str, to: &str| {
        lowered
            .dialog_lines
            .iter()
            .find(|d| d.player == player && d.from == from && d.to == to)
            .unwrap_or_else(|| panic!("missing dialog line {player} {from} -> {to}"))
    };
    let lord = find_line(true, "lord_talk", "divan_lord_audience");
    assert_eq!(lord.text, "What does your court say of the Divan's envoys?");
    let lord_reply = find_line(false, "divan_lord_audience", "lord_pretalk");
    assert!(lord_reply.text.contains("Trust is weighed longer than promises"), "lord reply: {}", lord_reply.text);
    let rumor = find_line(true, "arena_master_talk", "divan_rumor");
    assert_eq!(rumor.text, "Any word from the courts of Calradia?");
    let rumor_reply = find_line(false, "divan_rumor", "arena_master_talk");
    assert!(!rumor_reply.text.is_empty(), "arena master's live rumour text");

    // Flow and triggers: the envoy courier waits two game days on the map clock; the notice queue
    // runs every game hour; the world tick runs every game day (24 hours).
    assert_eq!(lowered.flows.len(), 1, "flows: {:?}", lowered.flows);
    let flow = &lowered.flows[0];
    assert_eq!((flow.feature.as_str(), flow.name.as_str(), flow.fid, flow.states), ("envoys", "envoy_courier", 1, 1));
    assert_eq!(flow.clocks.iter().copied().collect::<Vec<_>>(), vec![Clock::Game]);
    assert_eq!(format!("{:016x}", flow.fingerprint), "f5465bff3934cb15", "FlowMeta fingerprint matches flows.lock");
    assert!(
        lowered.schedule.iter().any(|s| s.file == "notices" && s.clock == Clock::Game && matches!(s.kind, uw_core::ScheduleKind::Every { period: 1 })),
        "hourly notice queue trigger missing: {:?}",
        lowered.schedule
    );
    assert!(
        lowered.schedule.iter().any(|s| s.file == "ai" && s.clock == Clock::Game && matches!(s.kind, uw_core::ScheduleKind::Every { period: 24 })),
        "daily world tick trigger missing: {:?}",
        lowered.schedule
    );

    // game_start calls ai.begin_campaign; the campaign seed places every rung of the ladder.
    let start = lowered
        .script_appends
        .iter()
        .find(|(name, _)| name == "game_start")
        .map(|(_, ops)| ops.as_slice())
        .expect("game_start append");
    assert!(has_call(start, "uw_ai_begin_campaign"), "game_start must call ai.begin_campaign");
    let campaign = ops_of(&lowered, "uw_ai_begin_campaign");
    for seed in [
        vec![0, 1_000, 5_000, 0, 14_000],
        vec![2_000, 5_000, 4_000, 55_000, 72_000],
        vec![3_000, 4_000, 1_000, 12_000, 48_000],
        vec![0, 4_000, 2_000, 30_000, 58_000],
        vec![1_000, 2_000, 3_000, 45_000, 64_000],
    ] {
        assert!(
            has_call_with_ints(campaign, "uw_treaties_seed_pair", &seed),
            "campaign seed missing pair call {seed:?}"
        );
    }
    assert!(has_op(campaign, "faction_set_slot", &[185]), "campaign seeds faction trust");
    assert!(has_op(campaign, "faction_set_slot", &[189]), "campaign seeds the Nords' mourning");
    assert!(has_call(campaign, "uw_notices_offer_truce"), "campaign queues the opening truce letter");
    assert!(
        campaign.iter().any(|op| op.name == "troop_raise_skill" && op.args.iter().any(|a| matches!(a, Arg::Int(2)))),
        "campaign raises the player's persuasion"
    );

    // Treaty ladder effects in the lowered operations.
    let trade = ops_of(&lowered, "uw_treaties_p_sign_trade");
    assert!(has_op(trade, "faction_get_slot", &[186]), "p_sign_trade reads the current pact");
    assert!(has_op(trade, "assign", &[2_000]) && has_op(trade, "faction_set_slot", &[186]), "p_sign_trade sets TRADE");
    assert!(has_op(trade, "assign", &[40_000]) && has_op(trade, "faction_set_slot", &[187]), "p_sign_trade sets 40 days");
    assert!(has_call_with_ints(trade, "uw_treaties_p_add_trust", &[8_000]), "p_sign_trade adds +8 trust");
    assert!(has_call_with_ints(trade, "change_player_relation_with_faction", &[3]), "p_sign_trade mirrors relation");
    assert!(has_op(trade, "set_relation", &[15]), "p_sign_trade sets Native relation 15");
    assert!(has_op(trade, "val_add", &[1_000]), "p_sign_trade counts one trade pact");
    let incident = ops_of(&lowered, "uw_treaties_pair_border_incident");
    assert!(has_op(incident, "store_sub", &[15_000]), "border incident drops trust by 15");
    assert!(has_op(incident, "val_add", &[1_000]), "border incident counts itself");

    let condolences = ops_of(&lowered, "uw_treaties_condolences_received");
    assert!(has_op(condolences, "faction_get_slot", &[189]), "condolences read the mourning slot");
    assert!(has_call_with_ints(condolences, "uw_treaties_p_add_trust", &[12_000]), "condolences add +12 trust");
    assert!(has_call_with_ints(condolences, "uw_treaties_p_add_trust", &[3_000]), "late condolences add +3 trust");
    assert!(has_call_with_ints(condolences, "change_player_relation_with_faction", &[5]), "condolences mirror relation");

    let tribute = ops_of(&lowered, "uw_treaties_advance_tribute");
    assert!(has_op(tribute, "troop_add_gold", &[25]), "incoming tribute pays 25 denars");
    assert!(has_op(tribute, "troop_remove_gold", &[25]), "outgoing tribute costs 25 denars");
    assert!(has_op(tribute, "faction_get_slot", &[190]) && has_op(tribute, "faction_get_slot", &[191]), "both tribute directions advance");
    assert!(has_op(tribute, "val_add", &[25_000]), "tribute_received counter grows by 25");
    assert!(has_op(tribute, "assign", &[5_000]), "a missed tribute payment sets WAR");
    assert!(tribute.iter().any(|op| op.name == "call_script" && matches!(op.args.first(), Some(Arg::Name(n)) if n == "script_change_player_relation_with_faction")), "missed tribute breaks the relation");

    let dispatch = ops_of(&lowered, "uw_envoys_dispatch_envoy");
    assert!(has_call(dispatch, "cf_uw_envoys_available"), "dispatch checks mission availability");
    assert!(has_call(dispatch, "uw_envoys_mission_cost"), "dispatch asks the mission fee");
    assert!(has_op(dispatch, "val_mul", &[1_000]), "purse comparison converts gold to fixed point");
    assert!(has_op(dispatch, "troop_remove_gold", &[]), "dispatch deducts the chancery fee");
    assert!(has_op(dispatch, "assign", &[1_000]), "dispatch marks the envoy active");
    assert!(has_call(dispatch, "uw_envoys_envoy_courier"), "dispatch starts the two-day courier flow");

    let resolve = ops_of(&lowered, "uw_envoys_resolve_envoy");
    for call in [
        "uw_treaties_p_make_truce",
        "uw_treaties_p_sign_trade",
        "uw_treaties_p_sign_defense",
        "uw_treaties_p_sign_alliance",
        "uw_treaties_start_tribute_in",
        "uw_treaties_start_tribute_out",
        "uw_treaties_condolences_received",
        "uw_notices_notify",
    ] {
        assert!(has_call(resolve, call), "resolve_envoy must be able to call {call}");
    }

    // Daily tick: age every pair, let the AI decide only while enabled, then each court's day.
    let day = ops_of(&lowered, "uw_ai_day_tick");
    let call_order: Vec<&str> = day
        .iter()
        .filter(|op| op.name == "call_script")
        .filter_map(|op| match op.args.first() {
            Some(Arg::Name(n)) => Some(n.strip_prefix("script_").unwrap_or(n)),
            _ => None,
        })
        .collect();
    let pos = |name: &str| call_order.iter().position(|c| *c == name).unwrap_or_else(|| panic!("day_tick missing {name}: {call_order:?}"));
    assert!(
        pos("uw_ai_begin_campaign") < pos("uw_state_next_day")
            && pos("uw_state_next_day") < pos("uw_treaties_age_pair")
            && pos("uw_treaties_age_pair") < pos("cf_uw_ai_ai_enabled")
            && pos("cf_uw_ai_ai_enabled") < pos("uw_ai_consider_pair")
            && pos("uw_ai_consider_pair") < pos("uw_ai_player_relation_day"),
        "day_tick call order: {call_order:?}"
    );

    // The settings standard library and every feature's key scripts are present.
    for name in [
        "uw_settings_make_toggle",
        "uw_settings_ModOption__configure",
        "uw_settings_ModOption__get",
        "uw_settings_ModOption__is_enabled",
        "uw_settings_ModOption__toggle",
        "uw_state_ensure_world",
        "uw_state_weather",
        "uw_treaties_pair_sign_trade",
        "uw_treaties_pair_sign_defense",
        "uw_treaties_pair_sign_alliance",
        "uw_treaties_player_accept_truce",
        "uw_treaties_player_accept_alliance",
        "uw_treaties_player_reject_alliance",
        "uw_notices_notify",
        "uw_notices_pop_notice",
        "uw_notices_offer_alliance",
        "uw_notices_demand_tribute",
        "uw_envoys_available",
        "uw_envoys_resolve_envoy",
        "uw_ai_shared_enemy",
        "uw_court_council_text",
        "uw_court_kingdom_brief",
        "uw_court_ledger_text",
        "uw_court_preferences_text",
        "uw_dialog_rumor_line",
    ] {
        let _ = ops_of(&lowered, name);
    }
}

/// The VM probe: runs the shipped Divan functions in `uw_sim` and records their outcomes in
/// ordinary UW globals so the test can assert exact fixed-point values.
const PROBE: &str = r#"
import state
import treaties
import envoys
import notices
import ai

var seed_war_pact = 0
var seed_war_fatigue = 0
var seed_alliance_pact = 0
var seed_alliance_days = 0
var seed_alliance_trust = 0
var seed_truce_pact = 0
var seed_truce_days = 0
var seed_truce_trust = 0
var seed_trade_pact = 0
var seed_trade_days = 0
var seed_trade_trust = 0
var seed_defense_pact = 0
var seed_defense_days = 0
var seed_defense_trust = 0
var seed_notice_count = 0
var seed_swadia_trust = 0
var seed_swadia_pact = 0
var seed_swadia_days = 0
var seed_vaegirs_trust = 0
var seed_vaegirs_pact = 0
var seed_vaegirs_war_days = 0
var seed_nords_mourning = 0
var seed_nords_trust = 0

var trade_pact = 0
var trade_days = 0
var trade_trust = 0
var trade_counter = 0
var blocked_trade_pact = 0
var blocked_trade_counter = 0

var condolence_first = 0
var condolence_mourning = 0
var condolence_trust = 0
var condolence_counter = 0
var condolence_second = 0
var condolence_second_trust = 0
var condolence_second_counter = 0

var truce_pact = 0
var truce_days = 0
var truce_war_days = 0
var truce_trust = 0

var tribute_in_start = 0
var tribute_in_pact = 0
var tribute_in_left = 0
var tribute_received = 0
var gold_after_receive = 0
var tribute_out_left = 0
var tribute_paid = 0
var gold_after_paid = 0
var failed_pact = 0
var failed_out = 0
var failed_trust = 0
var failed_wars = 0

var envoy_dispatched = 0
var envoy_second_dispatch = 0
var envoy_active = 0
var envoy_sent = 0
var envoy_gold = 0
var envoy_active_after = 0
var envoy_succeeded = 0
var envoy_nords_trust = 0
var envoy_notice_count = 0

var ai_initial = 0
var ai_off_value = 0
var ai_off_enabled = 0
var ai_on_value = 0

var incident_pact = 0
var incident_days = 0
var incident_trust = 0
var incident_counter = 0
var day_after_tick = 0

fn run_all() {
    seed_war_pact = treaties.pair_pact(0, 1)
    seed_war_fatigue = treaties.pair_fatigue(0, 1)
    seed_alliance_pact = treaties.pair_pact(2, 5)
    seed_alliance_days = treaties.pair_days(2, 5)
    seed_alliance_trust = treaties.pair_trust(2, 5)
    seed_truce_pact = treaties.pair_pact(3, 4)
    seed_truce_days = treaties.pair_days(3, 4)
    seed_truce_trust = treaties.pair_trust(3, 4)
    seed_trade_pact = treaties.pair_pact(0, 4)
    seed_trade_days = treaties.pair_days(0, 4)
    seed_trade_trust = treaties.pair_trust(0, 4)
    seed_defense_pact = treaties.pair_pact(1, 2)
    seed_defense_days = treaties.pair_days(1, 2)
    seed_defense_trust = treaties.pair_trust(1, 2)
    seed_notice_count = notices.notice_count
    let swadia = state.kingdom_of(0)
    let vaegirs = state.kingdom_of(1)
    let nords = state.kingdom_of(3)
    seed_swadia_trust = swadia.divan_trust
    seed_swadia_pact = swadia.divan_pact
    seed_swadia_days = swadia.divan_pact_days
    seed_vaegirs_trust = vaegirs.divan_trust
    seed_vaegirs_pact = vaegirs.divan_pact
    seed_vaegirs_war_days = vaegirs.divan_war_days
    seed_nords_mourning = nords.divan_mourning
    seed_nords_trust = nords.divan_trust

    swadia.divan_pact = 0
    swadia.divan_trust = 55
    swadia.divan_pact_days = 0
    treaties.p_sign_trade(swadia)
    trade_pact = swadia.divan_pact
    trade_days = swadia.divan_pact_days
    trade_trust = swadia.divan_trust
    trade_counter = treaties.trade_signed
    treaties.p_sign_trade(vaegirs)
    blocked_trade_pact = vaegirs.divan_pact
    blocked_trade_counter = treaties.trade_signed

    nords.divan_mourning = 4
    nords.divan_trust = 50
    if treaties.condolences_received(nords) {
        condolence_first = 1
    }
    condolence_mourning = nords.divan_mourning
    condolence_trust = nords.divan_trust
    condolence_counter = treaties.condolence_courts
    if treaties.condolences_received(nords) {
        condolence_second = 1
    }
    condolence_second_trust = nords.divan_trust
    condolence_second_counter = treaties.condolence_courts

    vaegirs.divan_pact = 5
    vaegirs.divan_trust = 30
    vaegirs.divan_war_days = 8
    treaties.p_make_truce(vaegirs)
    truce_pact = vaegirs.divan_pact
    truce_days = vaegirs.divan_pact_days
    truce_war_days = vaegirs.divan_war_days
    truce_trust = vaegirs.divan_trust

    treaties.start_tribute_in(swadia, 2)
    tribute_in_start = swadia.divan_tribute_in
    tribute_in_pact = swadia.divan_pact
    treaties.advance_tribute(swadia)
    tribute_in_left = swadia.divan_tribute_in
    tribute_received = treaties.tribute_received
    gold_after_receive = player.gold
    treaties.start_tribute_out(swadia, 2)
    treaties.advance_tribute(swadia)
    tribute_out_left = swadia.divan_tribute_out
    tribute_paid = treaties.tribute_paid
    gold_after_paid = player.gold
    treaties.start_tribute_out(swadia, 2)
    treaties.advance_tribute(swadia)
    failed_pact = swadia.divan_pact
    failed_out = swadia.divan_tribute_out
    failed_trust = swadia.divan_trust
    failed_wars = treaties.wars_declared

    player.add_gold(100)
    if envoys.dispatch_envoy(nords, 0) {
        envoy_dispatched = 1
    }
    if envoys.dispatch_envoy(nords, 0) {
        envoy_second_dispatch = 1
    }
    envoy_active = envoys.envoy_active
    envoy_sent = envoys.envoys_sent
    envoy_gold = player.gold
    envoys.resolve_envoy()
    envoy_active_after = envoys.envoy_active
    envoy_succeeded = envoys.envoys_succeeded
    envoy_nords_trust = nords.divan_trust
    envoy_notice_count = notices.notice_count

    ai_initial = ai.ai_option_value()
    ai.toggle_ai()
    ai_off_value = ai.ai_option_value()
    if ai.ai_enabled() {
        ai_off_enabled = 1
    }
    ai.toggle_ai()
    ai_on_value = ai.ai_option_value()

    treaties.pair_border_incident(3, 4)
    incident_pact = treaties.pair_pact(3, 4)
    incident_days = treaties.pair_days(3, 4)
    incident_trust = treaties.pair_trust(3, 4)
    incident_counter = treaties.incidents_seen

    ai.day_tick()
    day_after_tick = state.day()
}
"#;

fn to_sim_arg(arg: &Arg) -> uw_sim::Arg {
    match arg {
        Arg::Int(n) => uw_sim::Arg::Int(*n),
        Arg::Local(s) => uw_sim::Arg::Local(s.clone()),
        Arg::Global(s) => uw_sim::Arg::Global(s.clone()),
        Arg::Reg(r) => uw_sim::Arg::Reg(*r),
        Arg::Name(s) => uw_sim::Arg::Name(s.clone()),
        Arg::ScriptIndex(s) => uw_sim::Arg::Name(s.clone()),
        Arg::Text(s) => uw_sim::Arg::Text(s.clone()),
    }
}

fn to_sim_ops(ops: &[Op]) -> Vec<uw_sim::Op> {
    ops.iter()
        .map(|op| uw_sim::Op {
            name: op.name.clone(),
            args: op.args.iter().map(to_sim_arg).collect(),
            neg: op.neg,
            this_or_next: op.this_or_next,
        })
        .collect()
}

#[test]
fn parite_4_core_diplomacy_behaves_correctly_in_the_simulator() {
    let dir = example();
    let lowered = lower(&dir, Some(("probe", PROBE)), &SlotLock::new());
    let mut vm = uw_sim::Vm::new();
    // The probe never inspects Native relation values; stub the one Native script the example's
    // treaty functions call so the VM can run the diplomacy code itself.
    vm.add_script(
        "change_player_relation_with_faction",
        vec![uw_sim::Op::new("assign", vec![uw_sim::Arg::Reg(0), uw_sim::Arg::Int(0)])],
    );
    for (name, ops) in &lowered.scripts {
        vm.add_script(name.clone(), to_sim_ops(ops));
    }
    let start = lowered
        .script_appends
        .iter()
        .find(|(name, _)| name == "game_start")
        .map(|(_, ops)| ops.as_slice())
        .expect("game_start append");
    assert!(vm.run_ops(&to_sim_ops(start)).expect("game_start appends run in the simulator"));
    assert_eq!(vm.global("uw_ai_campaign_ready"), 1_000, "game_start must open the campaign");
    assert_eq!(vm.global("uw_state_world_ready"), 1_000, "game_start must create the world");

    assert!(vm.call("uw_probe_run_all", &[]).expect("the diplomacy probe runs in the simulator"));
    let global = |name: &str| vm.global(&format!("uw_probe_{name}"));
    for (name, expected) in [
        // Campaign seed: all five seeded pairs and the player's starting standing.
        ("seed_war_pact", 5_000),
        ("seed_war_fatigue", 25_000),
        ("seed_alliance_pact", 4_000),
        ("seed_alliance_days", 55_000),
        ("seed_alliance_trust", 72_000),
        ("seed_truce_pact", 1_000),
        ("seed_truce_days", 12_000),
        ("seed_truce_trust", 48_000),
        ("seed_trade_pact", 2_000),
        ("seed_trade_days", 30_000),
        ("seed_trade_trust", 58_000),
        ("seed_defense_pact", 3_000),
        ("seed_defense_days", 45_000),
        ("seed_defense_trust", 64_000),
        ("seed_notice_count", 1_000),
        ("seed_swadia_trust", 55_000),
        ("seed_swadia_pact", 2_000),
        ("seed_swadia_days", 30_000),
        ("seed_vaegirs_trust", 30_000),
        ("seed_vaegirs_pact", 5_000),
        ("seed_vaegirs_war_days", 8_000),
        ("seed_nords_mourning", 4_000),
        ("seed_nords_trust", 50_000),
        // Treaty step: +8 trust, 40 days, one trade pact; a warring court refuses.
        ("trade_pact", 2_000),
        ("trade_days", 40_000),
        ("trade_trust", 63_000),
        ("trade_counter", 1_000),
        ("blocked_trade_pact", 5_000),
        ("blocked_trade_counter", 1_000),
        // Condolences during mourning: received, +12 trust, mourning cleared, one count;
        // a second delegation after the mourning adds only +3 trust.
        ("condolence_first", 1_000),
        ("condolence_mourning", 0),
        ("condolence_trust", 62_000),
        ("condolence_counter", 1_000),
        ("condolence_second", 0),
        ("condolence_second_trust", 65_000),
        ("condolence_second_counter", 1_000),
        // Truce: +4 trust, 20 days, war days reset.
        ("truce_pact", 1_000),
        ("truce_days", 20_000),
        ("truce_war_days", 0),
        ("truce_trust", 34_000),
        // Tribute received (+25 gold/day), paid (-25 gold/day), then a missed payment:
        // casus belli, war declared, trust -10.
        ("tribute_in_start", 2_000),
        ("tribute_in_pact", 1_000),
        ("tribute_in_left", 1_000),
        ("tribute_received", 25_000),
        ("gold_after_receive", 25_000),
        ("tribute_out_left", 1_000),
        ("tribute_paid", 25_000),
        ("gold_after_paid", 0),
        ("failed_pact", 5_000),
        ("failed_out", 0),
        ("failed_trust", 53_000),
        ("failed_wars", 1_000),
        // Envoy: courtesy mission costs 30 of 100 gold, one envoy active at a time, +8 trust,
        // success counted and a report letter queued behind the opening truce offer.
        ("envoy_dispatched", 1_000),
        ("envoy_second_dispatch", 0),
        ("envoy_active", 1_000),
        ("envoy_sent", 1_000),
        ("envoy_gold", 70_000),
        ("envoy_active_after", 0),
        ("envoy_succeeded", 1_000),
        ("envoy_nords_trust", 73_000),
        ("envoy_notice_count", 2_000),
        // Preferences: AI starts on, toggles off and back on through std.settings.
        ("ai_initial", 1_000),
        ("ai_off_value", 0),
        ("ai_off_enabled", 0),
        ("ai_on_value", 1_000),
        // A border incident tears up the fragile Nords-Rhodoks truce and drops trust by 15.
        ("incident_pact", 0),
        ("incident_days", 0),
        ("incident_trust", 33_000),
        ("incident_counter", 1_000),
        // The daily tick advances the calendar by one day.
        ("day_after_tick", 1_000),
    ] {
        assert_eq!(global(name), expected, "probe value {name}");
    }
}

fn find_up(rel: &str) -> Option<PathBuf> {
    repo().ancestors().map(|dir| dir.join(rel)).find(|path| path.exists())
}

fn from_env(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap_or_else(|e| panic!("{}: {e}", to.display()));
    for entry in fs::read_dir(from).unwrap_or_else(|e| panic!("{}: {e}", from.display())).flatten() {
        let path = entry.path();
        let dest = to.join(entry.file_name());
        if path.is_dir() {
            copy_dir(&path, &dest);
        } else {
            fs::copy(&path, &dest).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        }
    }
}

#[test]
#[ignore = "heavy: full kit build of a temp copy of examples/parite_4 (~35 s); run with -- --ignored"]
fn parite_4_kit_build_produces_outputs_and_keeps_locks_stable() {
    let kit = from_env("UW_KIT_DIR").or_else(|| find_up("Module_system 1.171")).filter(|p| p.is_dir());
    let atlas = from_env("UW_ATLAS").or_else(|| find_up("target/uw-staging/atlas.json")).filter(|p| p.is_file());
    let python = from_env("UW_PYTHON").or_else(|| Some(PathBuf::from(r"C:\Python27\python.exe"))).filter(|p| p.is_file());
    let (Some(kit), Some(atlas), Some(python)) = (kit, atlas, python) else {
        eprintln!("parity_suite parite_4 kit build skipped: kit, atlas or Python 2.7 missing");
        return;
    };
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("parity-suite");
    let _ = fs::remove_dir_all(&root);
    let copy = root.join("parite_4");
    copy_dir(&example(), &copy);
    let before: Vec<(String, String)> = LOCKS.iter().map(|name| ((*name).to_string(), normalize(&read(&copy, name)))).collect();
    let home = root.join("home");
    let out = Command::new(env!("CARGO_BIN_EXE_uw"))
        .arg("build")
        .arg(&copy)
        .args(["--no-install", "--kit"])
        .arg(&kit)
        .arg("--atlas")
        .arg(&atlas)
        .arg("--python")
        .arg(&python)
        .current_dir(repo())
        .env("UW_HOME", &home)
        .env("UW_NO_AUTO_SETUP", "1")
        .output()
        .expect("run uw build");
    let output = format!("{}\n{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert!(out.status.success(), "examples/parite_4 kit build failed:\n{output}");

    for (name, original) in &before {
        let now = normalize(&read(&copy, name));
        assert_eq!(&now, original, "lock {name} changed on an unchanged rebuild");
    }

    let builds = home.join("build");
    let work: Vec<PathBuf> = fs::read_dir(&builds)
        .unwrap_or_else(|e| panic!("{}: {e}", builds.display()))
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    let [work] = work.as_slice() else {
        panic!("expected one build folder in {}: {work:?}", builds.display());
    };
    let tables_dir = work.join("staging").join("out");
    let mut tables: Vec<String> = fs::read_dir(&tables_dir)
        .unwrap_or_else(|e| panic!("{}: {e}", tables_dir.display()))
        .flatten()
        .filter(|entry| entry.path().is_file())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    tables.sort();
    assert_eq!(tables.len(), 32, "output tables: {tables:?}");

    let scripts = read(&tables_dir, "scripts.txt");
    for needle in [
        "uw_state_ensure_world",
        "uw_treaties_seed_pair",
        "uw_treaties_p_sign_trade",
        "uw_treaties_p_sign_defense",
        "uw_treaties_p_sign_alliance",
        "uw_treaties_advance_tribute",
        "uw_treaties_condolences_received",
        "uw_notices_pop_notice",
        "uw_envoys_dispatch_envoy",
        "uw_envoys_resolve_envoy",
        "uw_envoys_envoy_courier",
        "uw_ai_begin_campaign",
        "uw_ai_day_tick",
        "uw_court_read_world_board",
    ] {
        assert!(scripts.contains(needle), "scripts.txt missing {needle}");
    }
    let menus = read(&tables_dir, "menus.txt");
    for needle in [
        "divan_council",
        "divan_kingdom",
        "divan_ledger",
        "divan_preferences",
        "divan_offer_alliance",
        "divan_offer_truce",
        "divan_demand_tribute",
        "divan_envoy_report",
        "Visit_the_Divan_(diplomacy)",
        "Divan:_realm_preferences",
        "Hear_the_state_of_every_kingdom_pair",
        "A_ROYAL_LETTER_FROM",
    ] {
        assert!(menus.contains(needle), "menus.txt missing {needle}");
    }
    let conversation = read(&tables_dir, "conversation.txt");
    for needle in [
        "What_does_your_court_say_of_the_Divan's_envoys?",
        "Any_word_from_the_courts_of_Calradia?",
        "divan_lord_audience",
        "divan_rumor",
    ] {
        assert!(conversation.contains(needle), "conversation.txt missing {needle}");
    }
    let variables = read(&tables_dir, "variables.txt");
    for needle in [
        "uw_state_world",
        "uw_state_today",
        "uw_treaties_wars_declared",
        "uw_envoys_envoy_active",
        "uw_envoys_envoy_courier__state",
        "uw_ai_campaign_ready",
    ] {
        assert!(variables.contains(needle), "variables.txt missing {needle}");
    }
    assert!(tables_dir.join("simple_triggers.txt").is_file(), "simple_triggers.txt missing");
    assert!(tables_dir.join("quick_strings.txt").is_file(), "quick_strings.txt missing");

    let _ = fs::remove_dir_all(&root);
}

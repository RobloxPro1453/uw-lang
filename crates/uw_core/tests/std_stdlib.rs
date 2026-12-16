//! End-to-end `uw_sim` VM execution tests for the expanded pure-UW standard library
//! (`std.list` K1, `std.rand`, `std.curve`, `std.time` K3).

mod common;

use uw_atlas::Atlas;
use uw_core::lower::{lower, CoreData};

fn shared() -> &'static (CoreData, Atlas) {
    static SHARED: std::sync::OnceLock<(CoreData, Atlas)> = std::sync::OnceLock::new();
    SHARED.get_or_init(|| {
        (CoreData::builtin().expect("builtin core data"), common::atlas())
    })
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

fn run_vm(src: &str) -> uw_sim::Vm {
    let (data, atlas) = shared();
    let lowered = lower(&common::parse_files(&[("a", src)]), atlas, data)
        .unwrap_or_else(|e| panic!("stdlib lowering failed: {e:?}"));
    let mut vm = uw_sim::Vm::new();
    for (name, ops) in &lowered.scripts {
        vm.add_script(name.clone(), to_sim_ops(ops));
    }
    for (script_name, ops) in &lowered.script_appends {
        if script_name == "game_start" {
            vm.run_ops(&to_sim_ops(ops)).expect("game_start appends");
        }
    }
    assert!(vm.call("uw_a_run", &[]).unwrap(), "`run` completes");
    vm
}

#[test]
fn std_list_sort_copy_fill_swap_count_avg_and_seeded_shuffle() {
    let vm = run_vm(
        r#"
import std.list

var nums: list[5]
var backup: list[5]
var a0 = 0
var a1 = 0
var a2 = 0
var a3 = 0
var a4 = 0
var d0 = 0
var d4 = 0
var avg = 0
var cnt = 0
var shuf_sum = 0
var next_seed = 0

fn run() {
    nums[0] = 40
    nums[1] = 10
    nums[2] = 30
    nums[3] = 10
    nums[4] = 20

    cnt = list.count_eq(nums, 10)
    avg = list.average(nums)
    list.copy(backup, nums)

    list.sort_asc(nums)
    a0 = nums[0]
    a1 = nums[1]
    a2 = nums[2]
    a3 = nums[3]
    a4 = nums[4]

    list.sort_desc(backup)
    d0 = backup[0]
    d4 = backup[4]

    next_seed = list.shuffle_seeded(nums, 77)
    shuf_sum = list.sum(nums)

    list.fill(backup, 9)
    list.swap(backup, 0, 4)
}
"#,
    );
    assert_eq!(vm.global("uw_a_cnt"), 2_000);
    assert_eq!(vm.global("uw_a_avg"), 22_000);
    assert_eq!(vm.global("uw_a_a0"), 10_000);
    assert_eq!(vm.global("uw_a_a1"), 10_000);
    assert_eq!(vm.global("uw_a_a2"), 20_000);
    assert_eq!(vm.global("uw_a_a3"), 30_000);
    assert_eq!(vm.global("uw_a_a4"), 40_000);
    assert_eq!(vm.global("uw_a_d0"), 40_000);
    assert_eq!(vm.global("uw_a_d4"), 10_000);
    // Seeded shuffle preserves multiset sum (110) and advances seed deterministically.
    assert_eq!(vm.global("uw_a_shuf_sum"), 110_000);
    assert_ne!(vm.global("uw_a_next_seed"), 77_000);
}

#[test]
fn std_rand_deterministic_lcg_and_weighted_and_range() {
    let vm = run_vm(
        r#"
import std.rand

var s1 = 0
var s2 = 0
var r_lo = 0
var r_deg = 0
var ch0 = 0
var ch100 = 0
var w_empty = 0
var w_single = 0
var w: list[3]

fn run() {
    s1 = rand.lcg_next(42)
    s2 = rand.lcg_next(s1)
    r_lo = rand.lcg_in_range(s1, 10, 20)
    r_deg = rand.lcg_in_range(s1, 5, 5)
    if rand.chance(0) { ch0 = 1 }
    if rand.chance(100) { ch100 = 1 }
    w[0] = 0
    w[1] = 0
    w[2] = 0
    w_empty = rand.weighted(w)
    w[1] = 10
    w_single = rand.weighted(w)
}
"#,
    );
    // (42 * 257 + 1021) % 4096 = 11815 % 4096 = 3623
    assert_eq!(vm.global("uw_a_s1"), 3_623_000);
    assert_ne!(vm.global("uw_a_s2"), 3_623_000);
    // 10 + (3623 % 10) = 13
    assert_eq!(vm.global("uw_a_r_lo"), 13_000);
    assert_eq!(vm.global("uw_a_r_deg"), 5_000);
    assert_eq!(vm.global("uw_a_ch0"), 0);
    assert_eq!(vm.global("uw_a_ch100"), 1_000);
    assert_eq!(vm.global("uw_a_w_empty"), -1_000);
    assert_eq!(vm.global("uw_a_w_single"), 1_000);
}

#[test]
fn std_curve_remap_smoothstep_easing_approach_and_percent() {
    let vm = run_vm(
        r#"
import std.curve

var in_ok = 0
var in_no = 0
var rm = 0
var rmc = 0
var sm_mid = 0
var ei = 0
var eo = 0
var eio = 0
var app1 = 0
var app2 = 0
var pct = 0
var pct0 = 0

fn run() {
    if curve.in_range(5, 1, 10) { in_ok = 1 }
    if curve.in_range(11, 1, 10) { in_no = 1 }
    rm = curve.remap(5, 0, 10, 100, 200)
    rmc = curve.remap_clamped(25, 0, 10, 100, 200)
    sm_mid = curve.smoothstep(0, 10, 5)
    ei = curve.ease_in(0.5)
    eo = curve.ease_out(0.5)
    eio = curve.ease_in_out(0.5)
    app1 = curve.approach(10, 25, 4)
    app2 = curve.approach(23, 25, 4)
    pct = curve.percent(3, 4)
    pct0 = curve.percent(3, 0)
}
"#,
    );
    assert_eq!(vm.global("uw_a_in_ok"), 1_000);
    assert_eq!(vm.global("uw_a_in_no"), 0);
    assert_eq!(vm.global("uw_a_rm"), 150_000);
    assert_eq!(vm.global("uw_a_rmc"), 200_000);
    assert_eq!(vm.global("uw_a_sm_mid"), 500); // 0.500
    assert_eq!(vm.global("uw_a_ei"), 250); // 0.250
    assert_eq!(vm.global("uw_a_eo"), 750); // 0.750
    assert_eq!(vm.global("uw_a_eio"), 500); // 0.500
    assert_eq!(vm.global("uw_a_app1"), 14_000);
    assert_eq!(vm.global("uw_a_app2"), 25_000);
    assert_eq!(vm.global("uw_a_pct"), 75_000);
    assert_eq!(vm.global("uw_a_pct0"), 0);
}

#[test]
fn std_list_higher_order_fn_values_run_in_vm() {
    let vm = run_vm(
        r#"
import std.list

var vals: list[5]
var n_big = 0
var has_big = 0
var all_pos = 0
var all_big = 0
var first_big = 0
var sum_dbl = 0
var after0 = 0
var after4 = 0

fn is_big(x: number) -> bool {
    return x >= 20
}

fn is_pos(x: number) -> bool {
    return x > 0
}

fn double_it(x: number) -> number {
    return x * 2
}

fn run() {
    vals[0] = 5
    vals[1] = 25
    vals[2] = 10
    vals[3] = 30
    vals[4] = 20

    n_big = list.count_where(vals, is_big)
    if list.any_where(vals, is_big) { has_big = 1 }
    if list.all_where(vals, is_pos) { all_pos = 1 }
    if list.all_where(vals, is_big) { all_big = 1 }
    first_big = list.find_where(vals, is_big)
    sum_dbl = list.sum_by(vals, double_it)
    list.apply(vals, double_it)
    after0 = vals[0]
    after4 = vals[4]
}
"#,
    );
    assert_eq!(vm.global("uw_a_n_big"), 3_000);
    assert_eq!(vm.global("uw_a_has_big"), 1_000);
    assert_eq!(vm.global("uw_a_all_pos"), 1_000);
    assert_eq!(vm.global("uw_a_all_big"), 0);
    assert_eq!(vm.global("uw_a_first_big"), 1_000);
    assert_eq!(vm.global("uw_a_sum_dbl"), 180_000);
    assert_eq!(vm.global("uw_a_after0"), 10_000);
    assert_eq!(vm.global("uw_a_after4"), 40_000);
}

#[test]
fn std_settings_and_debug_and_time_timer_run_in_vm() {
    let vm = run_vm(
        r#"
import std.settings
import std.debug
import std.time

var tog_init = 0
var tog_after = 0
var sld_inc = 0
var sld_clamped = 0
var sld_reset = 0
var c0 = 0
var passed = 0
var failed = 0
var timer_rem = 0
var timer_done = 0

fn run() {
    let tog = settings.make_toggle(true)
    if tog.is_enabled() { tog_init = 1 }
    tog_after = tog.toggle()

    let sld = settings.make_slider(50, 0, 100, 15)
    sld_inc = sld.increment()
    sld.set(999)
    sld_clamped = sld.get()
    sld.reset()
    sld_reset = sld.get()

    debug.reset_all()
    c0 = debug.counter_inc(0, 3)
    c0 = debug.counter_inc(0, 4)
    debug.assert_eq(sld_inc, 65, "slider")
    debug.assert_true(tog_after == 0, "toggle")
    debug.assert_eq(1, 2, "expected_fail")
    passed = debug.assert_passed
    failed = debug.assert_failed

    let t = time.cooldown(12)
    timer_rem = t.remaining_hours()
    if t.is_done() { timer_done = 1 }
}
"#,
    );
    assert_eq!(vm.global("uw_a_tog_init"), 1_000);
    assert_eq!(vm.global("uw_a_tog_after"), 0);
    assert_eq!(vm.global("uw_a_sld_inc"), 65_000);
    assert_eq!(vm.global("uw_a_sld_clamped"), 100_000);
    assert_eq!(vm.global("uw_a_sld_reset"), 50_000);
    assert_eq!(vm.global("uw_a_c0"), 7_000);
    assert_eq!(vm.global("uw_a_passed"), 2_000);
    assert_eq!(vm.global("uw_a_failed"), 1_000);
    // In fresh uw_sim VM, `store_current_hours` is 0, so a 12h cooldown has 12h remaining and is not done.
    assert_eq!(vm.global("uw_a_timer_rem"), 12_000);
    assert_eq!(vm.global("uw_a_timer_done"), 0);
}

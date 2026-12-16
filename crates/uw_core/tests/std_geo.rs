//! End-to-end `uw_sim` VM execution tests for `std.geo` (pure UW 2D geometry).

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

fn run_geo(src: &str) -> uw_sim::Vm {
    let (data, atlas) = shared();
    let lowered = lower(&common::parse_files(&[("a", src)]), atlas, data)
        .unwrap_or_else(|e| panic!("std.geo lowering failed: {e:?}"));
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
fn geo_circle_and_rect_and_dist_sq() {
    let vm = run_geo(
        r#"
import std.geo

var d = 0
var c_in = 0
var c_out = 0
var c_neg = 0
var r_in = 0
var r_out = 0

fn run() {
    d = geo.dist_sq(1, 2, 4, 6)
    if geo.in_circle(3, 4, 0, 0, 5) { c_in = 1 }
    if geo.in_circle(4, 4, 0, 0, 5) { c_out = 1 }
    if geo.in_circle(0, 0, 0, 0, -1) { c_neg = 1 }
    if geo.in_rect(-95, 25, -100, 20, -90, 30) { r_in = 1 }
    if geo.in_rect(-89, 25, -100, 20, -90, 30) { r_out = 1 }
}
"#,
    );
    // 3^2 + 4^2 = 25 (stored at x1000 milli scale = 25000)
    assert_eq!(vm.global("uw_a_d"), 25_000);
    assert_eq!(vm.global("uw_a_c_in"), 1_000);
    assert_eq!(vm.global("uw_a_c_out"), 0);
    assert_eq!(vm.global("uw_a_c_neg"), 0);
    assert_eq!(vm.global("uw_a_r_in"), 1_000);
    assert_eq!(vm.global("uw_a_r_out"), 0);
}

#[test]
fn geo_concave_polygon_ray_casting_and_centroid() {
    // L-shaped concave polygon:
    // (0,0) -> (20,0) -> (20,10) -> (10,10) -> (10,20) -> (0,20)
    // Inside: (5, 5), (5, 15), (15, 5)
    // Outside (in the concave notch!): (15, 15)
    // Outside (far away): (-5, 5), (25, 5)
    let vm = run_geo(
        r#"
import std.geo

var px: list[6]
var py: list[6]
var in1 = 0
var in2 = 0
var in3 = 0
var notch = 0
var far_left = 0
var far_right = 0
var cx = 0
var cy = 0

fn run() {
    px[0] = 0
    py[0] = 0
    px[1] = 20
    py[1] = 0
    px[2] = 20
    py[2] = 10
    px[3] = 10
    py[3] = 10
    px[4] = 10
    py[4] = 20
    px[5] = 0
    py[5] = 20

    if geo.point_in_poly(5, 5, px, py, 6) { in1 = 1 }
    if geo.point_in_poly(5, 15, px, py, 6) { in2 = 1 }
    if geo.point_in_poly(15, 5, px, py, 6) { in3 = 1 }
    if geo.point_in_poly(15, 15, px, py, 6) { notch = 1 }
    if geo.point_in_poly(-5, 5, px, py, 6) { far_left = 1 }
    if geo.point_in_poly(25, 5, px, py, 6) { far_right = 1 }
    cx = geo.poly_centroid_x(px, 6)
    cy = geo.poly_centroid_y(py, 6)
}
"#,
    );
    assert_eq!(vm.global("uw_a_in1"), 1_000, "(5,5) inside L-shape");
    assert_eq!(vm.global("uw_a_in2"), 1_000, "(5,15) inside upper arm");
    assert_eq!(vm.global("uw_a_in3"), 1_000, "(15,5) inside lower arm");
    assert_eq!(vm.global("uw_a_notch"), 0, "(15,15) outside concave notch");
    assert_eq!(vm.global("uw_a_far_left"), 0, "(-5,5) outside");
    assert_eq!(vm.global("uw_a_far_right"), 0, "(25,5) outside");
    // Centroid of 6 vertices: (0+20+20+10+10+0)/6 = 60/6 = 10
    assert_eq!(vm.global("uw_a_cx"), 10_000);
    assert_eq!(vm.global("uw_a_cy"), 10_000);
}

#[test]
fn geo_waypoints_and_segment_distance() {
    let vm = run_geo(
        r#"
import std.geo

var wx: list[4]
var wy: list[4]
var near = 0
var next_loop = 0
var next_clamp = 0
var seg_mid = 0
var seg_end = 0

fn run() {
    wx[0] = -100
    wy[0] = 20
    wx[1] = -80
    wy[1] = 25
    wx[2] = -60
    wy[2] = 10
    wx[3] = -90
    wy[3] = 5

    near = geo.nearest_waypoint(-62, 11, wx, wy, 4)
    next_loop = geo.next_waypoint(3, 4, true)
    next_clamp = geo.next_waypoint(3, 4, false)
    // Segment (0,0) -> (10,0): point (5, 3) has perpendicular dist 3 -> dist_sq = 9
    seg_mid = geo.point_segment_dist_sq(5, 3, 0, 0, 10, 0)
    // Point (14, 3) clamps to endpoint (10, 0): dx=4, dy=3 -> dist_sq = 25
    seg_end = geo.point_segment_dist_sq(14, 3, 0, 0, 10, 0)
}
"#,
    );
    assert_eq!(vm.global("uw_a_near"), 2_000, "nearest waypoint is index 2");
    assert_eq!(vm.global("uw_a_next_loop"), 0, "looping wraps 3 -> 0");
    assert_eq!(vm.global("uw_a_next_clamp"), 3_000, "non-looping clamps at 3");
    assert_eq!(vm.global("uw_a_seg_mid"), 9_000, "perp dist_sq = 9");
    assert_eq!(vm.global("uw_a_seg_end"), 25_000, "endpoint dist_sq = 25");
}

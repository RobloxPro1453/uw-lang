//! Positions (`pos`, DIL_V1 §4; ROADMAP B2.6): a kit position lands in one of the compiler's position registers
//! (never `pos63`), a `pos` never becomes a number by itself, `var home: pos` keeps four numbers in the save,
//! and a `pos` parameter crosses a call as those four numbers.

use uw_core::lower::CoreData;
use uw_core::{Arg, Lowered, Op};

mod common;
use common::{lower_err, lower_ok, try_lower};

fn script<'a>(lowered: &'a Lowered, name: &str) -> &'a [Op] {
    let found: Vec<_> = lowered.scripts.iter().filter(|(script, _)| script.ends_with(name)).collect();
    assert_eq!(found.len(), 1, "script {name} once");
    &found[0].1
}

fn names(ops: &[Op]) -> Vec<&str> {
    ops.iter().map(|op| op.name.as_str()).collect()
}

/// The compiler's own position registers (`pos53`…), never one Native uses.
fn pos_pool() -> Vec<String> {
    let data = CoreData::builtin().expect("builtin data");
    data.registers.position.uw_pool.iter().map(|reg| format!("pos{reg}")).collect()
}

#[test]
fn a_kit_position_lands_in_the_compilers_own_register_and_its_parts_are_numbers() {
    let lowered = lower_ok(&[("s", "var n = 0\nfn f(a: agent) {\n  let p = a.position\n  n = p.x + p.z\n}\n")]);
    let ops = script(&lowered, "f");
    let get = ops.iter().find(|op| op.name == "agent_get_position").expect("reads the position");
    let Arg::Name(reg) = &get.args[0] else { panic!("{get:?}") };
    assert!(pos_pool().contains(reg), "{reg} is one of the compiler's own");
    assert_ne!(reg, "pos63", "pos63 is never used");
    assert!(ops.iter().any(|op| op.name == "position_get_x" && op.args[1] == Arg::Name(reg.clone())), "{ops:?}");
    assert!(ops.iter().any(|op| op.name == "position_get_z" && op.args[1] == Arg::Name(reg.clone())), "{ops:?}");
}

#[test]
fn a_pos_given_to_a_number_is_an_error_that_names_its_parts() {
    let msg = lower_err(&[("s", "var n = 0\nfn f(a: agent) {\n  let p = a.position\n  n = p\n}\n")]);
    assert!(msg.contains("'p' is a pos"), "{msg}");
    assert!(msg.contains("`p.x`"), "{msg}");
    let msg = lower_err(&[("s", "var home: pos\nvar n = 0\nfn f() {\n  n = home + 1\n}\n")]);
    assert!(msg.contains("'home' is a pos"), "{msg}");
}

#[test]
fn a_number_given_to_a_pos_is_an_error() {
    let msg = lower_err(&[("s", "var home: pos\nfn f() {\n  home = 5\n}\n")]);
    assert!(msg.contains("'home' is a pos") && msg.contains("a.position"), "{msg}");
    let msg = lower_err(&[("s", "var home: pos\nfn f() {\n  home += (1, 2)\n}\n")]);
    assert!(msg.contains("only takes `=`"), "{msg}");
}

#[test]
fn a_feature_pos_is_four_saved_numbers_written_and_read_with_the_kits_words() {
    let src = "var home: pos\nvar n = 0\nfn mark(a: agent) {\n  home = a.position\n}\nfn back() {\n  let p = home\n  n = p.y + home.x\n}\n";
    let lowered = lower_ok(&[("s", src)]);
    let mark = script(&lowered, "mark");
    assert_eq!(
        names(mark)[2..],
        ["set_fixed_point_multiplier", "position_get_x", "position_get_y", "position_get_z", "position_get_rotation_around_z"],
        "{mark:?}"
    );
    let columns: Vec<&Arg> = mark[3..].iter().map(|op| &op.args[0]).collect();
    assert_eq!(
        columns,
        ["x", "y", "z", "rot_z"].map(|c| Arg::Global(format!("$uw_s_home__{c}"))).iter().collect::<Vec<_>>()
    );
    let back = script(&lowered, "back");
    let names = names(back);
    let init = names.iter().position(|n| *n == "init_position").expect("built again");
    assert_eq!(
        names[init..init + 6],
        ["init_position", "set_fixed_point_multiplier", "position_set_x", "position_set_y", "position_set_z", "position_rotate_z"]
    );
    // `home.x` reads the kept number as it is
    assert!(back.iter().any(|op| op.args.contains(&Arg::Global("$uw_s_home__x".into()))), "{back:?}");
    // W0301: only the turn around z is kept
    assert!(lowered.warnings.iter().any(|w| w.message.contains("W0301") && w.message.contains("home")), "{:?}", lowered.warnings);
}

#[test]
fn a_pos_with_a_start_value_or_a_clashing_name_is_refused() {
    let msg = lower_err(&[("s", "var agent.home: pos = 3\n")]);
    assert!(msg.contains("starts at (0, 0, 0)"), "{msg}");
    let msg = lower_err(&[("s", "var home: pos = 3\n")]);
    assert!(msg.contains("starts at (0, 0, 0)"), "{msg}");
    // a name that would share a global with one of the four numbers, in either order
    let msg = lower_err(&[("s", "var home: pos\nvar home__x = 0\n")]);
    assert!(msg.contains("pick another name"), "{msg}");
    let msg = lower_err(&[("s", "var home__rot_z = 0\nvar home: pos\n")]);
    assert!(msg.contains("pick another name"), "{msg}");
}

#[test]
fn a_pos_parameter_crosses_the_call_as_four_numbers_and_is_a_copy_inside() {
    let src = "var n = 0\nfn east(p: pos) -> number {\n  pos.move_x(p, 100)\n  return p.x\n}\nfn f(a: agent) {\n  let q = a.position\n  n = east(q) + q.x\n}\n";
    let lowered = lower_ok(&[("s", src)]);
    let east = script(&lowered, "east");
    let params: Vec<&Op> = east.iter().filter(|op| op.name == "store_script_param").collect();
    assert_eq!(params.len(), 4, "x, y, z, turn: {east:?}");
    assert!(names(east).contains(&"position_rotate_z"), "{east:?}");
    let f = script(&lowered, "f");
    let call = f.iter().find(|op| op.name == "call_script").expect("calls east");
    assert_eq!(call.args.len(), 5, "script + four numbers: {call:?}");
    assert!(names(f).contains(&"position_get_rotation_around_z"), "{f:?}");
    // position registers are shared by every script: the caller's live `q` is put back right after the call
    let get = f.iter().find(|op| op.name == "agent_get_position").expect("q");
    let q = get.args[0].clone();
    let at = f.iter().position(|op| op.name == "call_script").expect("call");
    let back = f[at + 1..].iter().position(|op| op.name == "init_position" && op.args[0] == q).expect("q rebuilt");
    let read = f.iter().rposition(|op| op.name == "position_get_x" && op.args[1] == q).expect("q.x");
    assert!(at + 1 + back < read, "q is rebuilt before `q.x` reads it: {f:?}");
    // a number where a pos is wanted
    let msg = lower_err(&[("s", "var n = 0\nfn east(p: pos) -> number {\n  return p.x\n}\nfn f() {\n  n = east(3)\n}\n")]);
    assert!(msg.contains("parameter 'p' is a pos"), "{msg}");
}

#[test]
fn let_copies_a_pos_so_moving_the_copy_never_moves_the_first() {
    let lowered = lower_ok(&[("s", "var n = 0\nfn f(a: agent) {\n  let p = a.position\n  let q = p\n  pos.move_y(q, 300)\n  n = p.y\n}\n")]);
    let ops = script(&lowered, "f");
    let copy = ops.iter().find(|op| op.name == "copy_position").expect("q is a copy");
    assert_ne!(copy.args[0], copy.args[1], "{copy:?}");
    let moved = ops.iter().find(|op| op.name == "position_move_y").expect("moves q");
    assert_eq!(moved.args[0], copy.args[0], "the copy moves, not p");
}

#[test]
fn an_inline_fn_takes_a_pos_as_a_copy() {
    let src = "var n = 0\ninline fn ahead(p: pos) {\n  pos.move_y(p, 300)\n  n = p.y\n}\nfn f(a: agent) {\n  let q = a.position\n  ahead(q)\n  n += q.y\n}\n";
    let lowered = try_lower(&[("s", src)]).unwrap_or_else(|e| panic!("{e:?}"));
    let ops = script(&lowered, "f");
    let copy = ops.iter().find(|op| op.name == "copy_position").expect("a copy for the body");
    let moved = ops.iter().find(|op| op.name == "position_move_y").expect("moves the copy");
    assert_eq!(moved.args[0], copy.args[0], "{ops:?}");
    assert_ne!(copy.args[0], copy.args[1], "{ops:?}");
}

#[test]
fn a_pos_answer_comes_back_as_four_numbers_and_is_built_again_by_the_caller() {
    let src = "var n = 0\nfn spot(a: agent) -> pos {\n  return a.position\n}\nfn f(a: agent) {\n  let p = spot(a)\n  n = p.x\n}\n";
    let lowered = lower_ok(&[("s", src)]);
    let data = CoreData::builtin().expect("builtin data");
    let regs: Vec<Arg> = data.registers.numeric.uw_pool[..4].iter().map(|r| Arg::Reg(*r as u8)).collect();
    let spot = script(&lowered, "spot");
    for (op, reg) in ["position_get_x", "position_get_y", "position_get_z", "position_get_rotation_around_z"].iter().zip(&regs) {
        assert!(spot.iter().any(|o| o.name == *op && &o.args[0] == reg), "{op} into {reg:?}: {spot:?}");
    }
    let f = script(&lowered, "f");
    let at = f.iter().position(|op| op.name == "call_script").expect("call");
    // copied right after the call, then built again in a position register of the caller's
    for (offset, reg) in regs.iter().enumerate() {
        assert_eq!(f[at + 1 + offset].name, "assign", "{f:?}");
        assert_eq!(&f[at + 1 + offset].args[1], reg, "{f:?}");
    }
    let init = f[at..].iter().find(|op| op.name == "init_position").expect("rebuilt");
    let Arg::Name(reg) = &init.args[0] else { panic!("{init:?}") };
    assert!(pos_pool().contains(reg), "{reg}");
    assert!(f.iter().any(|op| op.name == "position_get_x" && op.args[1] == Arg::Name(reg.clone())), "{f:?}");
    // a pos answer is never a number, and a `-> pos` function returns a pos
    let msg = lower_err(&[("s", "var n = 0\nfn spot(a: agent) -> pos {\n  return a.position\n}\nfn f(a: agent) {\n  n = spot(a)\n}\n")]);
    assert!(msg.contains("gives a pos") && msg.contains("let p = spot"), "{msg}");
    let msg = lower_err(&[("s", "fn spot() -> pos {\n  return 5\n}\n")]);
    assert!(msg.contains("is a pos"), "{msg}");
    let msg = lower_err(&[("s", "inline fn spot(a: agent) -> pos {\n  return a.position\n}\n")]);
    assert!(msg.contains("inline fn") && msg.contains("pos"), "{msg}");
}

#[test]
fn a_pos_field_is_four_slots_on_every_object() {
    let src = "var agent.home: pos\nvar n = 0\nfn mark(a: agent) {\n  a.home = a.position\n}\nfn back(a: agent) {\n  let p = a.home\n  n = p.y + a.home.x\n}\n";
    let lowered = lower_ok(&[("s", src)]);
    let mark = script(&lowered, "mark");
    let sets: Vec<&Op> = mark.iter().filter(|op| op.name == "agent_set_slot").collect();
    assert_eq!(sets.len(), 4, "x, y, z, turn: {mark:?}");
    assert!(names(mark).contains(&"position_get_rotation_around_z"), "{mark:?}");
    let back = script(&lowered, "back");
    let gets = back.iter().filter(|op| op.name == "agent_get_slot").count();
    assert_eq!(gets, 5, "four to build `p`, one for `a.home.x`: {back:?}");
    assert!(names(back).contains(&"position_rotate_z"), "{back:?}");
    assert!(lowered.warnings.iter().any(|w| w.message.contains("W0301") && w.message.contains("agent.home")), "{:?}", lowered.warnings);
    // a pos field is never a number, takes only a pos, and is declared once
    let msg = lower_err(&[("s", "var troop.home: pos\nvar n = 0\nfn f(t: troop) {\n  n = t.home\n}\n")]);
    assert!(msg.contains("is a pos"), "{msg}");
    let msg = lower_err(&[("s", "var troop.home: pos\nfn f(t: troop) {\n  t.home = 3\n}\n")]);
    assert!(msg.contains("'t.home' is a pos"), "{msg}");
    let msg = lower_err(&[("s", "var agent.home: pos\nvar agent.home__x = 0\n")]);
    assert!(msg.contains("home__x"), "{msg}");
}

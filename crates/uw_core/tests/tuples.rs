//! Tuples (DIL_V1 §4.5, §7; ROADMAP B2.7): a function gives several values with `return (a, b)`, `let (a, b) = …`
//! unpacks them, `let t = …` keeps them and `t.0` reads one; a kit operation with several results gives a tuple.
//! The values travel in the compiler's own registers (`kit-meta/registers.toml`), never in one Native uses.

use uw_core::lower::kit::multi_output_ops;
use uw_core::lower::CoreData;
use uw_core::{Arg, Lowered, Op};

mod common;
use common::{lower_err, lower_ok};

fn script<'a>(lowered: &'a Lowered, name: &str) -> &'a [Op] {
    let found: Vec<_> = lowered.scripts.iter().filter(|(script, _)| script.ends_with(name)).collect();
    assert_eq!(found.len(), 1, "script {name} once");
    &found[0].1
}

/// The compiler's own number registers, in order (never one Native uses).
fn uw_regs() -> Vec<u8> {
    let data = CoreData::builtin().expect("builtin data");
    data.registers.numeric.uw_pool.iter().map(|reg| *reg as u8).collect()
}

fn local(name: &str) -> Arg {
    Arg::Local(name.to_owned())
}

const SPLIT: &str = "var total = 0\nfn split(n) {\n  return (n / 2, n - 1)\n}\n";

#[test]
fn a_function_returns_two_values_in_the_compilers_own_registers() {
    let lowered = lower_ok(&[("s", &format!("{SPLIT}fn use() {{\n  let (a, b) = split(10)\n  total = a + b\n}}\n"))]);
    let regs = uw_regs();
    let split = script(&lowered, "split");
    let writes: Vec<&Op> = split.iter().filter(|op| matches!(op.args.first(), Some(Arg::Reg(_)))).collect();
    assert_eq!(writes.len(), 2, "{split:?}");
    assert_eq!(writes[0].args[0], Arg::Reg(regs[0]));
    assert_eq!(writes[1].args[0], Arg::Reg(regs[1]));
    assert!(!split.iter().any(|op| op.args.contains(&Arg::Reg(0))), "a tuple never goes through reg0: {split:?}");
    let used = script(&lowered, "use");
    let call = used.iter().position(|op| op.name == "call_script").expect("calls split");
    // right after the call, the values are copied out of the registers, in order
    assert_eq!(used[call + 1].args[1], Arg::Reg(regs[0]), "{used:?}");
    assert_eq!(used[call + 2].args[1], Arg::Reg(regs[1]), "{used:?}");
    let named: Vec<&Op> = used.iter().filter(|op| op.name == "assign" && (op.args[0] == local(":a") || op.args[0] == local(":b"))).collect();
    assert_eq!(named.len(), 2, "both names are set: {used:?}");
}

#[test]
fn an_inner_tuple_never_borrows_or_overwrites_an_outer_one() {
    let three = "fn three() {\n  return (1, 2, 3)\n}\n";
    // inner `t` has two values: `t.2` must not reach the outer `t`'s third value
    let src = format!("var total = 0\n{three}fn two() {{\n  return (4, 5)\n}}\nfn use() {{\n  let t = three()\n  if total > 0 {{\n    let t = two()\n    total = t.2\n  }}\n}}\n");
    let msg = lower_err(&[("s", &src)]);
    assert!(msg.contains("holds 2 values"), "{msg}");
    // inner `t` gets holders of its own, so the outer `t.0` still reads the outer value
    let src = format!("var total = 0\n{three}fn use() {{\n  let t = three()\n  if total > 0 {{\n    let t = three()\n    t.0 = 9\n  }}\n  total = t.0\n}}\n");
    let lowered = lower_ok(&[("s", &src)]);
    let used = script(&lowered, "use");
    let holders: std::collections::BTreeSet<&String> = used
        .iter()
        .flat_map(|op| op.args.iter())
        .filter_map(|arg| match arg {
            Arg::Local(n) if n.starts_with(":_uw") && n.ends_with("_t_0") => Some(n),
            _ => None,
        })
        .collect();
    assert_eq!(holders.len(), 2, "outer and inner `t.0` live in two places: {used:?}");
    let write = used.iter().find(|op| op.name == "assign" && op.args.get(1) == Some(&Arg::Int(9000))).expect("t.0 = 9");
    let last_read = used.iter().rev().find(|op| op.args.iter().skip(1).any(|a| matches!(a, Arg::Local(n) if holders.contains(n)))).expect("total = t.0 reads a holder");
    assert!(!last_read.args[1..].contains(&write.args[0]), "the outer t.0 is not the inner one: {used:?}");
}

#[test]
fn a_tuple_returned_inside_a_while_is_still_a_tuple() {
    let src = "var total = 0\nfn g(n) {\n  while true max 1 {\n    return (n, 2)\n  }\n}\nfn use() {\n  let (a, b) = g(3)\n  total = a + b\n}\n";
    let lowered = lower_ok(&[("s", src)]);
    let regs = uw_regs();
    let g = script(&lowered, "g");
    let writes: Vec<&Op> = g.iter().filter(|op| matches!(op.args.first(), Some(Arg::Reg(_)))).collect();
    assert_eq!(writes.len(), 2, "both values leave through the compiler's registers: {g:?}");
    assert_eq!(writes[0].args[0], Arg::Reg(regs[0]));
    assert_eq!(writes[1].args[0], Arg::Reg(regs[1]));
}

#[test]
fn unpacking_swaps_without_reading_a_value_it_just_wrote() {
    let lowered = lower_ok(&[("s", "var total = 0\nfn f(x, y) {\n  let (x, y) = (y, x)\n  total = x - y\n}\n")]);
    let f = script(&lowered, "f");
    let to_x = f.iter().position(|op| op.name == "assign" && op.args[0] == local(":x")).expect("x is set");
    let to_y = f.iter().position(|op| op.name == "assign" && op.args[0] == local(":y")).expect("y is set");
    assert_ne!(f[to_y].args[1], local(":x"), "y must not read the x just written: {f:?}");
    assert!(to_x < to_y);
}

#[test]
fn a_tuple_kept_whole_is_read_with_dot_number() {
    let lowered = lower_ok(&[("s", &format!("{SPLIT}fn use() {{\n  let t = split(8)\n  total = t.1\n  t.0 = 4\n  total += t.0\n}}\n"))]);
    let used = script(&lowered, "use");
    let holder = |suffix: &str| used.iter().flat_map(|op| op.args.iter()).find_map(|arg| match arg { Arg::Local(n) if n.starts_with(":_uw") && n.ends_with(suffix) => Some(arg.clone()), _ => None });
    let second = holder("_t_1").expect("t.1 has a holder of its own");
    let reads_second = used.iter().any(|op| op.args.iter().skip(1).any(|arg| *arg == second));
    assert!(reads_second, "`t.1` reads the second value: {used:?}");
    let writes_first = used.iter().any(|op| op.name == "assign" && Some(&op.args[0]) == holder("_t_0").as_ref() && op.args.get(1) == Some(&Arg::Int(4000)));
    assert!(writes_first, "`t.0 = 4` writes the first value: {used:?}");
}

#[test]
fn written_kinds_make_the_values_objects() {
    let lowered = lower_ok(&[(
        "s",
        "var total = 0\nfn pick(a: agent): (agent, number) {\n  return (a, 5)\n}\nfn use(b: agent) {\n  let (x, n) = pick(b)\n  total = x.hit_points + n\n}\n",
    )]);
    let used = script(&lowered, "use");
    let hp = used.iter().find(|op| op.name == "store_agent_hit_points").expect("x is an agent: {used:?}");
    assert_eq!(hp.args[1], local(":x"), "{used:?}");
}

#[test]
fn a_kit_operation_with_several_results_gives_a_tuple() {
    // found from the kit's meaning data (`yazilir`), not a hand list
    let easy: Vec<&str> = multi_output_ops().iter().map(|op| op.easy.as_str()).collect();
    for name in ["scene.boundaries", "mouse.world_projection", "ray.cast"] {
        assert!(easy.contains(&name), "{name} in {easy:?}");
    }
    let lowered = lower_ok(&[(
        "s",
        "var total = 0\nfn edges() {\n  let (lo, hi) = scene.boundaries()\n  total = lo.x + hi.x\n}\n",
    )]);
    let edges = script(&lowered, "edges");
    let op = edges.iter().find(|op| op.name == "get_scene_boundaries").expect("the kit operation: {edges:?}");
    let pos_pool = CoreData::builtin().unwrap().registers.position.uw_pool;
    let regs: Vec<String> = op.args.iter().map(|arg| match arg {
        Arg::Name(name) => name.clone(),
        other => panic!("a position register, got {other:?}"),
    }).collect();
    assert_ne!(regs[0], regs[1], "two results, two registers");
    for reg in &regs {
        let number: usize = reg.trim_start_matches("pos").parse().unwrap();
        assert!(pos_pool.contains(&number), "{reg} is one of the compiler's own position registers");
    }
}

#[test]
fn a_kit_operation_that_can_fail_gives_none_when_it_does() {
    let lowered = lower_ok(&[(
        "s",
        "var total = 0\nfn look() {\n  let start = (1, 2)\n  let (prop, hit) = ray.cast(start, 50)\n  total = hit.x\n}\n",
    )]);
    let look = script(&lowered, "look");
    let cast = look.iter().position(|op| op.name == "cast_ray").expect("cast_ray: {look:?}");
    assert_eq!(look[cast - 1].name, "try_begin", "{look:?}");
    assert_eq!(look[cast + 1].name, "try_end", "{look:?}");
    // when nothing is hit, the result is set beforehand (an object to none, -1; a number to 0), never left stale
    let result = &look[cast].args[0];
    let preset = look[..cast].iter().any(|op| op.name == "assign" && op.args.first() == Some(result));
    assert!(preset, "the result is set before the ray is cast: {look:?}");
    assert!(look[..cast].iter().any(|op| op.name == "set_fixed_point_multiplier"), "the length is a fixed-point number");
    // the optional length may be left out
    lower_ok(&[("s", "fn look() {\n  let p = (1, 2)\n  let (prop, hit) = ray.cast(p)\n}\n")]);
}

#[test]
fn nested_tuples_are_an_error() {
    let message = lower_err(&[("s", "fn f() {\n  return ((1, 2), 3)\n}\n")]);
    assert!(message.contains("cannot hold another tuple"), "{message}");
    assert!(message.contains('\n'), "with a help line: {message}");
    let message = lower_err(&[("s", &format!("{SPLIT}fn use() {{\n  let (a, b) = (split(1), 2)\n}}\n"))]);
    assert!(message.contains("cannot hold another tuple"), "{message}");
}

#[test]
fn a_tuple_in_a_list_is_an_error() {
    let message = lower_err(&[("s", &format!("var cells: list[4]\n{SPLIT}fn use() {{\n  cells[0] = split(3)\n}}\n"))]);
    assert!(message.contains("a list element holds one value, not a tuple"), "{message}");
    assert!(message.contains('\n'), "with a help line: {message}");
}

#[test]
fn unpacking_into_the_wrong_number_of_names_is_an_error() {
    let message = lower_err(&[("s", "fn three() {\n  return (1, 2, 3)\n}\nfn use() {\n  let (a, b) = three()\n}\n")]);
    assert!(message.contains("gives 3 values, but 2 name(s)"), "{message}");
    assert!(message.contains("let (a, b, v2)"), "the help writes the right line: {message}");
    let message = lower_err(&[("s", "fn f(n) {\n  if n > 1 {\n    return (1, 2)\n  } else {\n    return (1, 2, 3)\n  }\n}\n")]);
    assert!(message.contains("gives 2 values, but this `return` gives 3"), "{message}");
}

#[test]
fn a_tuple_used_as_a_number_is_an_error() {
    let message = lower_err(&[("s", &format!("{SPLIT}fn use() {{\n  total = split(4) + 1\n}}\n"))]);
    assert!(message.contains("gives 2 values (a tuple), not one number"), "{message}");
    assert!(message.contains("let (v0, v1) = split(…)"), "{message}");
    let message = lower_err(&[("s", &format!("{SPLIT}fn use() {{\n  let t = split(4)\n  total = t\n}}\n"))]);
    assert!(message.contains("'t' holds 2 values (a tuple), not one number"), "{message}");
    let message = lower_err(&[("s", &format!("{SPLIT}fn use() {{\n  let t = split(4)\n  total = t.2\n}}\n"))]);
    assert!(message.contains("`t.0` … `t.1`"), "{message}");
}

#[test]
fn an_object_value_needs_its_kind_written() {
    let message = lower_err(&[("s", "fn pick(a: agent) {\n  return (a, 5)\n}\n")]);
    assert!(message.contains("fn f(…): (agent, number)"), "{message}");
}

#[test]
fn positions_still_work_as_before() {
    // `(x, y)` where one value is wanted stays a position (grep `a position is written`)
    lower_ok(&[("s", "fn f() {\n  let p = (0.5, 0.5)\n}\n")]);
}

#[test]
fn a_tuples_text_is_stored_after_the_calls_of_its_numbers() {
    let src = "fn size(t: text) -> number {
  display.message(t)
  return 4
}
fn pair() -> (text, number) {
  return (\"mine\", size(\"other\"))
}
fn use() {
  let (t, n) = pair()
  display.message(\"{t} {n}\")
}
";
    let lowered = lower_ok(&[("s", src)]);
    let pair = script(&lowered, "pair");
    let call = pair.iter().position(|op| op.name == "call_script").expect("calls size");
    let mine = pair.iter().position(|op| op.args.iter().any(|a| matches!(a, Arg::Text(t) if t.contains("mine")))).expect("the text");
    assert!(mine > call, "the call would write over the answer: {pair:?}");
}

#[test]
fn a_tuple_with_a_text_is_unpacked_not_kept_whole() {
    let pair = "fn pair() -> (text, number) {\n  return (\"mine\", 4)\n}\n";
    let err = lower_err(&[("s", &format!("{pair}fn use() {{\n  let t = pair()\n}}\n"))]);
    assert!(err.contains("`let (v0, v1) = …`"), "{err}");
}

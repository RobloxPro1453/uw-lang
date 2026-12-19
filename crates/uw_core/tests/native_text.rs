//! `uw_core::native`: the text `uw new <mod>` writes for Native's code, read back into operations.

use uw_atlas::Atlas;
use uw_core::native::{self, read, write, Arg, Native, Op};

fn atlas() -> Atlas {
    Atlas::from_path(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/atlas_kit.json")).expect("the kit fixture loads")
}

/// `["party_get_slot :lord p_town_6 7", …]`
fn shown(atlas: &Atlas, ops: &[Op]) -> Vec<String> {
    let arg = |arg: &Arg| match arg {
        Arg::Int(n) if n >> 56 == 1 => format!("reg{}", n & 0xff),
        Arg::Int(n) => n.to_string(),
        Arg::Str(s) => s.clone(),
    };
    let name = |code: u64| {
        let plain = code & 0x0fff_ffff;
        // the kit has two names for these two; the fixture lists the older one first
        let old = |name: &str| match name {
            "else_try_begin" => "else_try".to_owned(),
            "end_try" => "try_end".to_owned(),
            name => name.to_owned(),
        };
        let op = atlas.ops.iter().find(|op| op.code == plain).unwrap_or_else(|| panic!("operation {plain}"));
        let not = if code & 0x8000_0000 != 0 { "neg|" } else { "" };
        let or = if code & 0x4000_0000 != 0 { "this_or_next|" } else { "" };
        format!("{or}{not}{}", old(&op.name))
    };
    ops.iter().map(|op| std::iter::once(name(op.code)).chain(op.args.iter().map(arg)).collect::<Vec<_>>().join(" ")).collect()
}

fn read_ops(text: &str) -> Vec<String> {
    let atlas = atlas();
    let native = Native::new(&atlas).expect("the fixture has operations");
    let ops = read::read(&native, text, None).unwrap_or_else(|e| panic!("{e}\n{text}"));
    shown(&atlas, &ops)
}

fn error(text: &str) -> String {
    let atlas = atlas();
    let native = Native::new(&atlas).expect("the fixture has operations");
    read::read(&native, text, None).expect_err("must not read").to_string()
}

#[test]
fn a_line_is_an_operation() {
    assert_eq!(
        read_ops("center = party.town_6\nowner = center.lord\ncenter.lord = troop.player\n"),
        ["assign :center p_town_6", "party_get_slot :owner :center 7", "party_set_slot :center 7 trp_player"]
    );
    assert_eq!(read_ops("count = 1\ncount += 2\ncount *= count\n"), ["assign :count 1", "val_add :count 2", "val_mul :count :count"]);
    assert_eq!(read_ops("global.my_gold = 5\n"), ["assign $my_gold 5"]);
}

#[test]
fn conditions_nest_and_join() {
    assert_eq!(
        read_ops("a = 1\nif a == 1 and a != 2 {\n    a = 3\n} else if a > 4 {\n    a = 5\n} else {\n    a = 6\n}\n"),
        [
            "assign :a 1", "try_begin", "eq :a 1", "neg|eq :a 2", "assign :a 3", "else_try", "gt :a 4", "assign :a 5", "else_try",
            "assign :a 6", "try_end",
        ]
    );
    let either = read_ops("a = 1\nrequire a == 1 or a == 2\n");
    assert_eq!(either, ["assign :a 1", "this_or_next|eq :a 1", "eq :a 2"]);
}

#[test]
fn a_loop_closes_itself() {
    let ops = read_ops("for i in 0..5 {\n    reg0 = i\n}\n");
    assert_eq!(ops, ["try_for_range :i 0 5", "assign reg0 :i", "try_end"]);
}

#[test]
fn an_error_names_its_line_and_what_to_write() {
    let unset = error("a = 1\nb = missing_name\n");
    assert!(unset.contains("line 2") && unset.contains("missing_name"), "{unset}");
    let word = error("troop.player.no_such_word()\n");
    assert!(word.contains("line 1") && word.contains("no_such_word"), "{word}");
    let open = error("if 1 == 1 {\n    reg0 = 1\n");
    assert!(open.contains("line"), "{open}");
}

#[test]
fn a_projects_own_things_are_known() {
    let atlas = atlas();
    let mut native = Native::new(&atlas).unwrap();
    assert!(read::read(&native, "reg0 = troop.my_guard\n", None).is_err(), "nobody added it yet");
    native.add_record("trp_my_guard");
    native.add_constant("guard_wage", "12").unwrap();
    native.add_constant("guard", "troop.my_guard").unwrap();
    let ops = read::read(&native, "reg0 = guard_wage\nreg1 = guard\nreg2 = troop.my_guard\n", None).unwrap();
    assert_eq!(shown(&atlas, &ops), ["assign reg0 12", "assign reg1 trp_my_guard", "assign reg2 trp_my_guard"]);
    let taken = native.add_constant("guard_wage", "13").unwrap_err();
    assert!(taken.contains("guard_wage"), "{taken}");
    // a block's own variable of that name wins, so a new constant cannot break Native's code
    let ops = read::read(&native, "guard_wage = 3\nreg0 = guard_wage\n", None).unwrap();
    assert_eq!(shown(&atlas, &ops), ["assign :guard_wage 3", "assign reg0 :guard_wage"]);
    assert!(native.add_constant("other", "a + ").is_err());
}

#[test]
fn what_is_written_reads_back() {
    let atlas = atlas();
    let native = Native::new(&atlas).unwrap();
    let code = |name: &str| atlas.ops.iter().find(|op| op.name == name).unwrap_or_else(|| panic!("{name}")).code;
    let op = |name: &str, args: &[&str]| Op {
        code: code(name),
        args: args.iter().map(|a| a.parse().map(Arg::Int).unwrap_or_else(|_| Arg::Str((*a).to_owned()))).collect(),
    };
    let ops = vec![
        op("store_script_param", &[":center", "1"]),
        op("try_begin", &[]),
        op("party_slot_eq", &[":center", "7", "trp_player"]),
        op("party_get_slot", &[":owner", ":center", "7"]),
        op("str_store_troop_name", &["4", ":owner"]),
        op("display_message", &["@{s4} has it."]),
        op("else_try", &[]),
        op("val_add", &["$g_x", "1"]),
        op("try_end", &[]),
    ];
    let text = write::write(&native, &ops, &|_, _| None, Some("some_script")).expect("every operation is the kit's");
    let back = read::read(&native, &text, Some("some_script")).unwrap_or_else(|e| panic!("{e}\n{text}"));
    assert_eq!(native::first_difference(&ops, &back), None, "{text}");
    assert!(text.contains("if "), "{text}");
    assert!(!text.contains("try_begin") && !text.contains("str_store_troop_name"), "{text}");
}

#[test]
fn another_operation_is_a_difference_but_another_local_name_is_not() {
    let atlas = atlas();
    let native = Native::new(&atlas).unwrap();
    let read = |text: &str| read::read(&native, text, None).unwrap();
    assert_eq!(native::first_difference(&read("a = 1\nreg0 = a\n"), &read("b = 1\nreg0 = b\n")), None);
    assert!(native::first_difference(&read("a = 1\nb = 2\nreg0 = a\n"), &read("a = 1\nb = 2\nreg0 = b\n")).is_some());
    assert!(native::first_difference(&read("reg0 = 1\n"), &read("reg0 = 2\n")).is_some());
}

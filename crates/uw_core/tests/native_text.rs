//! `uw_core::native`: the text `uw new <mod>` writes for Native's code, read back into operations.

use uw_atlas::Atlas;
use uw_core::native::{self, read, tidy, write, Arg, Native, Op};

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

/// What [`write::write_together`] makes of `ops`, and what it gives back.
fn together(atlas: &Atlas, ops: &[Op], script: Option<&str>) -> (String, tidy::Exact) {
    let native = Native::new(atlas).unwrap();
    let registers = tidy::Registers::new(&native, &[]);
    let together = write::Together { registers: Some(&registers), ..Default::default() };
    write::write_together(&native, ops, &|_, _| None, script, &together).expect("every operation is the kit's")
}

fn op(atlas: &Atlas, name: &str, args: &[&str]) -> Op {
    let code = atlas.ops.iter().find(|op| op.name == name).unwrap_or_else(|| panic!("{name}")).code;
    Op { code, args: args.iter().map(|a| a.parse().map(Arg::Int).unwrap_or_else(|_| Arg::Str((*a).to_owned()))).collect() }
}

#[test]
fn a_text_says_its_values_and_keeps_natives_registers() {
    let atlas = atlas();
    let native = Native::new(&atlas).unwrap();
    // the condition stands between the value and its text, and has nothing to do with it
    let ops = vec![
        op(&atlas, "assign", &[":center", "p_town_6"]),
        op(&atlas, "str_store_party_name", &["4", ":center"]),
        op(&atlas, "party_slot_eq", &[":center", "7", "trp_player"]),
        op(&atlas, "display_message", &["@{s4} is yours."]),
    ];
    let (text, exact) = together(&atlas, &ops, None);
    assert!(text.contains("\"{center.name} is yours.\""), "{text}");
    let back = read::read_exact(&native, &text, None, &exact).unwrap();
    assert_eq!(native::first_difference(&ops, &back), None, "{text}");

    // a line added next to it leaves Native's register in place; a changed text gets one of its own
    let more = format!("{text}reg1 = 5\n");
    let back = shown(&atlas, &read::read_exact(&native, &more, None, &exact).unwrap());
    assert!(back.contains(&"str_store_party_name 4 :center".to_owned()), "{back:?}");
    let changed = text.replace("is yours", "is ours");
    let back = shown(&atlas, &read::read_exact(&native, &changed, None, &exact).unwrap());
    assert!(back.contains(&"str_store_party_name 40 :center".to_owned()) && back.contains(&"display_message @{s40} is ours.".to_owned()), "{back:?}");
}

#[test]
fn a_register_read_later_keeps_its_line() {
    let atlas = atlas();
    let ops = vec![
        op(&atlas, "str_store_party_name", &["4", "p_town_6"]),
        op(&atlas, "display_message", &["@{s4} is yours."]),
        op(&atlas, "display_message", &["@Long live {s4}!"]),
    ];
    let (text, _) = together(&atlas, &ops, None);
    assert!(text.contains("town_6_name = party.town_6.name\n") && text.contains("{town_6_name} is yours."), "{text}");

    // set again in another arm is not set on this way through
    let ops = vec![
        op(&atlas, "try_begin", &[]),
        op(&atlas, "str_store_party_name", &["4", "p_town_6"]),
        op(&atlas, "display_message", &["@{s4} is yours."]),
        op(&atlas, "else_try", &[]),
        op(&atlas, "str_store_party_name", &["4", "p_town_6"]),
        op(&atlas, "try_end", &[]),
        op(&atlas, "display_message", &["@Long live {s4}!"]),
    ];
    let (text, _) = together(&atlas, &ops, None);
    assert_eq!(text.matches("town_6_name = party.town_6.name\n").count(), 2, "{text}");
}

#[test]
fn steps_of_one_value_are_one_line_and_the_last_is_the_answer() {
    let atlas = atlas();
    let native = Native::new(&atlas).unwrap();
    let ops = vec![
        op(&atlas, "store_script_param", &[":price", "1"]),
        op(&atlas, "store_script_param", &[":penalty", "2"]),
        op(&atlas, "val_add", &[":price", "1"]),
        op(&atlas, "assign", &[":total", ":price"]),
        op(&atlas, "val_mul", &[":total", ":penalty"]),
        op(&atlas, "val_div", &[":total", "100"]),
        Op { code: op(&atlas, "assign", &[]).code, args: vec![Arg::Int(1 << 56), Arg::Str(":total".into())] },
    ];
    let (text, exact) = together(&atlas, &ops, Some("price"));
    assert!(text.contains("total = price * penalty / 100\n") && text.ends_with("return total\n"), "{text}");
    let back = read::read_exact(&native, &text, Some("price"), &exact).unwrap();
    assert_eq!(native::first_difference(&ops, &back), None, "{text}");

    assert_eq!(
        read_ops("a = 2\nb = 3\nc = (a + b) * 4 - a\n"),
        ["assign :a 2", "assign :b 3", "store_add :c :a :b", "val_mul :c 4", "val_sub :c :a"]
    );
    let early = read::read(&native, "return 1\nreg1 = 2\n", Some("price")).expect_err("more after it").to_string();
    assert!(early.contains("line 1") && early.contains("last thing"), "{early}");
    assert!(error("return 1\n").contains("only a script"), "{}", error("return 1\n"));
}

#[test]
fn a_place_that_is_read_again_is_not_worked_out_in() {
    // `c` is still needed after the first step
    let ops = read_ops("a = 2\nc = 3\nc = (a + 1) * c\n");
    assert!(!ops.contains(&"store_add :c :a 1".to_owned()), "{ops:?}");
}

#[test]
fn a_slip_of_the_pen_is_found() {
    let atlas = atlas();
    let native = Native::new(&atlas).unwrap();
    let slips = |text: &str| read::suspects(&native, text, None, &tidy::Exact::default()).into_iter().map(|(name, _)| name).collect::<Vec<_>>();
    assert_eq!(slips("center = party.town_6\ncenterr = party.town_6\nreg0 = center\n"), ["centerr"]);
    assert_eq!(slips("center = party.town_6\nreg0 = center\n"), Vec::<String>::new());
    assert_eq!(slips("g_never_heard_of = 1\n"), ["g_never_heard_of"]);
    assert_eq!(slips("global.g_never_heard_of = 1\n"), Vec::<String>::new());
}

#[test]
fn the_kits_variables_and_numbers_have_names_of_uws_own() {
    let mut atlas = atlas();
    // Native's code has a local called `talk_agent`: that variable is told apart
    native::speak(&mut atlas, &[vec![Op { code: 0, args: vec![Arg::Str(":talk_agent".into())] }]]);
    let native = Native::new(&atlas).unwrap();
    let ops = |text: &str| shown(&atlas, &read::read(&native, text, None).unwrap_or_else(|e| panic!("{e}\n{text}")));
    assert_eq!(ops("talk_troop = troop.player\n"), ["assign $g_talk_troop trp_player"]);
    assert_eq!(ops("the_talk_agent = 1\n"), ["assign $g_talk_agent 1"]);
    assert_eq!(ops("talk_agent = 1\n"), ["assign :talk_agent 1"]);
    // the kit's own name still means the same
    assert_eq!(ops("g_talk_troop = troop.player\n"), ["assign $g_talk_troop trp_player"]);
    assert_eq!(ops("a = occupation.kingdom_hero\n"), ops("a = slto_kingdom_hero\n"));
    // and what is written says it
    let (text, _) = together(&atlas, &[op(&atlas, "assign", &["$g_talk_troop", "0"])], None);
    assert_eq!(text, "talk_troop = 0\n");
}

#[test]
fn never_and_always_are_words() {
    assert_eq!(read_ops("if false {\n    a = 1\n}\n"), ["try_begin", "eq 1 0", "assign :a 1", "try_end"]);
    assert_eq!(read_ops("if true {\n    a = 1\n}\n")[1], "eq 1 1");
}

#[test]
fn a_project_with_the_kits_names_keeps_its_own() {
    // `native_text = 2`: no list of UW's is in the way of a local's name
    assert_eq!(read_ops("party_type = 1\nwalker = party_type\n"), ["assign :party_type 1", "assign :walker :party_type"]);
}

#[test]
fn a_place_for_an_overlay_is_written_where_it_is_used() {
    let atlas = atlas();
    let native = Native::new(&atlas).unwrap();
    let ops = vec![
        op(&atlas, "position_set_x", &["1", "10"]),
        op(&atlas, "position_set_y", &["1", "700"]),
        op(&atlas, "overlay_set_position", &[":box", "1"]),
        op(&atlas, "position_set_x", &["1", "20"]),
        op(&atlas, "position_set_y", &["1", "600"]),
        op(&atlas, "overlay_set_size", &[":box", "1"]),
    ];
    // the kit's source says `pos1` where the operation takes a position
    let names = |op: usize, arg: usize| (arg == 1 && op != 2 && op != 5 || arg == 2 && (op == 2 || op == 5)).then_some("pos1");
    let registers = tidy::Registers::new(&native, &[]);
    let together = write::Together { registers: Some(&registers), ..Default::default() };
    let (text, exact) = write::write_together(&native, &ops, &names, None, &together).unwrap();
    assert!(text.contains("= (10, 700)\n") && text.contains("= (20, 600)\n") && !text.contains("pos1"), "{text}");
    let back = read::read_exact(&native, &text, None, &exact).unwrap();
    assert_eq!(native::first_difference(&ops, &back), None, "{text}");

    // changed, it makes a new position of its own
    let changed = text.replace("(10, 700)", "(15, 700)");
    let back = shown(&atlas, &read::read_exact(&native, &changed, None, &exact).unwrap());
    assert_eq!(back[..4], ["init_position 53", "position_set_x 53 15", "position_set_y 53 700", "overlay_set_position :box 53"], "{back:?}");

    // a position read after the line keeps its lines
    let mut kept = ops.clone();
    kept.truncate(3);
    kept.push(op(&atlas, "position_set_y", &["1", "600"]));
    kept.push(op(&atlas, "overlay_set_size", &[":box", "1"]));
    let (text, _) = write::write_together(&native, &kept, &names, None, &together).unwrap();
    assert!(!text.contains("(10, 700)"), "{text}");
}

#[test]
fn a_position_a_block_makes_itself_has_a_name() {
    let atlas = atlas();
    let native = Native::new(&atlas).unwrap();
    let ops = vec![
        op(&atlas, "agent_get_position", &["1", ":player_agent"]),
        op(&atlas, "agent_set_position", &[":other", "1"]),
    ];
    let names = |op: usize, arg: usize| (op == 0 && arg == 1 || op == 1 && arg == 2).then_some("pos1");
    let registers = tidy::Registers::new(&native, &[]);
    let together = write::Together { registers: Some(&registers), ..Default::default() };
    let (text, exact) = write::write_together(&native, &ops, &names, None, &together).unwrap();
    assert!(text.contains("player_agent_position = ") && !text.contains("pos1"), "{text}");
    let back = read::read_exact(&native, &text, None, &exact).unwrap();
    assert_eq!(native::first_difference(&ops, &back), None, "{text}");

    // another block may count on it: there it stays `pos1`
    let outside = write::Together { registers: Some(&registers), outside: [tidy::Reg::Position(1)].into(), ..Default::default() };
    let (text, _) = write::write_together(&native, &ops, &names, None, &outside).unwrap();
    assert!(text.contains("pos1"), "{text}");
}

#[test]
fn a_script_names_a_position_only_when_no_caller_reads_it() {
    let atlas = atlas();
    let native = Native::new(&atlas).unwrap();
    let make = op(&atlas, "agent_get_position", &["1", ":player_agent"]);
    let take = op(&atlas, "agent_set_position", &[":other", "1"]);
    let script = vec![make.clone(), take.clone()];
    let call = |name: &str| Op { code: atlas.op("call_script").unwrap().code, args: vec![Arg::Str(name.into())] };
    let block = |script: Option<&str>, ops: Vec<Op>, record: usize| tidy::Known { script: script.map(str::to_owned), ops, shown: Default::default(), record };
    let text = |blocks: Vec<tidy::Known>| {
        let registers = tidy::Registers::new(&native, &blocks);
        let together = write::Together { registers: Some(&registers), outside: registers.after("go"), ..Default::default() };
        let names = |op: usize, arg: usize| (op == 0 && arg == 1 || op == 1 && arg == 2).then_some("pos1");
        let (text, exact) = write::write_together(&native, &script, &names, Some("go"), &together).unwrap();
        let back = read::read_exact(&native, &text, Some("go"), &exact).unwrap();
        assert_eq!(native::first_difference(&script, &back), None, "{text}");
        text
    };
    let go = || block(Some("go"), script.clone(), 0);
    assert!(!text(vec![go(), block(None, vec![call("script_go")], 1)]).contains("pos1"));
    // read right after the call, by a caller's caller, by the next block of the record, by the next turn of a loop
    assert!(text(vec![go(), block(None, vec![call("script_go"), take.clone()], 1)]).contains("pos1"));
    let through = block(Some("through"), vec![call("script_go")], 1);
    assert!(text(vec![go(), through, block(None, vec![call("script_through"), take.clone()], 2)]).contains("pos1"));
    assert!(text(vec![go(), block(None, vec![call("script_go")], 1), block(None, vec![take.clone()], 1)]).contains("pos1"));
    assert!(!text(vec![go(), block(None, vec![call("script_go")], 1), block(None, vec![take.clone()], 2)]).contains("pos1"));
    let turn = vec![op(&atlas, "try_for_range", &[":i", "0", "3"]), take.clone(), call("script_go"), op(&atlas, "try_end", &[])];
    assert!(text(vec![go(), block(None, turn, 1)]).contains("pos1"));
    // made anew before it is read
    assert!(!text(vec![go(), block(None, vec![call("script_go"), make.clone(), take.clone()], 1)]).contains("pos1"));
}

/// Native keeps two things in `s1`, one after the other. Each has its name, and a changed text that needs both at
/// once gets both.
#[test]
fn two_values_of_one_register_have_two_names() {
    let atlas = atlas();
    let native = Native::new(&atlas).unwrap();
    let name = |who: &str| op(&atlas, "str_store_troop_name", &["1", who]);
    let say = |text: &str| op(&atlas, "display_message", &[text]);
    let ops = vec![name(":hero"), say("@One: {s1}"), say("@Again: {s1}"), name(":enemy"), say("@Two: {s1}"), say("@Three: {s1}")];
    let registers = std::sync::Arc::new(tidy::Registers::new(&native, &[]));
    let together = write::Together { registers: Some(&registers), ..Default::default() };
    let (text, mut exact) = write::write_together(&native, &ops, &|_, _| None, None, &together).unwrap();
    assert!(text.contains("{hero_name}") && text.contains("{enemy_name}") && !text.contains("s1"), "{text}");
    exact.registers = Some(registers.clone());
    assert_eq!(native::first_difference(&ops, &read::read_exact(&native, &text, None, &exact).unwrap()), None);
    // the first one is said once more behind the second
    let changed = text.replace("Three: {enemy_name}", "Three: {hero_name}");
    assert_ne!(changed, text);
    let got = read::read_exact(&native, &changed, None, &exact).unwrap();
    let stores: Vec<&Arg> = got.iter().filter(|op| op.code == ops[0].code).map(|op| &op.args[0]).collect();
    assert_eq!(stores.len(), 2);
    assert_ne!(stores[0], stores[1], "{got:?}");
    let Arg::Int(hero) = stores[0] else { panic!("{got:?}") };
    assert_eq!(got.last().unwrap().args, [Arg::Str(format!("@Three: {{s{hero}}}"))]);
}

#[test]
fn a_text_kept_over_a_call_is_not_overwritten() {
    let atlas = atlas();
    let native = Native::new(&atlas).unwrap();
    let inner = read::read(&native, "name = troop.player.name\nmessage(\"{name}\")\n", Some("inner")).unwrap();
    let call = Op { code: atlas.op("call_script").unwrap().code, args: vec![Arg::Str("script_inner".into())] };
    let mut outer = inner.clone();
    outer.insert(1, call.clone());
    let block = |script: &str, ops: &[Op], record: usize| tidy::Known { script: Some(script.to_owned()), ops: ops.to_vec(), shown: Default::default(), record };
    let found = |outer: &[Op]| {
        let blocks = [block("inner", &inner, 0), block("outer", outer, 1)];
        tidy::clashes(&native, &blocks, &tidy::Registers::new(&native, &blocks), &|_| true)
    };
    // the same register on both sides of the call
    let clash = found(&outer);
    assert!(matches!(clash.as_slice(), [(1, taken)] if taken.len() == 1), "{clash:?}");
    // told to keep away from it, the reader takes another
    let exact = tidy::Exact::default().avoiding(clash[0].1.clone());
    let mut other = read::read_exact(&native, "name = troop.player.name\nmessage(\"{name}\")\n", Some("inner"), &exact).unwrap();
    assert_ne!(other, inner);
    other.insert(1, call.clone());
    assert!(found(&other).is_empty());
    // nothing is kept over a call that comes last
    let mut last = inner.clone();
    last.push(call);
    assert!(found(&last).is_empty());
}

#[test]
fn a_position_with_a_name_gets_a_register() {
    let atlas = atlas();
    let native = Native::new(&atlas).unwrap();
    let ops = read::read(&native, "spot = agent(1).position\nother = agent(2).position\nagent(3).position = spot\nagent(4).position = other\n", None).unwrap();
    let number = |arg: &Arg| match arg { Arg::Int(n) => *n, Arg::Str(name) => panic!("{name} is no position") };
    let (spot, other) = (number(&ops[0].args[0]), number(&ops[1].args[0]));
    assert!((40..52).contains(&spot) && (40..52).contains(&other) && spot != other, "{spot} {other}");
    assert_eq!((number(&ops[2].args[1]), number(&ops[3].args[1])), (spot, other));
    // the same register on both sides of a call is a clash here too
    let inner = read::read(&native, "spot = agent(1).position\nagent(2).position = spot\n", Some("inner")).unwrap();
    let mut outer = inner.clone();
    outer.insert(1, Op { code: atlas.op("call_script").unwrap().code, args: vec![Arg::Str("script_inner".into())] });
    let block = |script: &str, ops: &[Op], record: usize| tidy::Known { script: Some(script.to_owned()), ops: ops.to_vec(), shown: Default::default(), record };
    let blocks = [block("inner", &inner, 0), block("outer", &outer, 1)];
    assert_eq!(tidy::clashes(&native, &blocks, &tidy::Registers::new(&native, &blocks), &|_| true).len(), 1);
}

#[test]
fn a_new_position_is_written_where_it_is_used() {
    let atlas = atlas();
    let native = Native::new(&atlas).unwrap();
    let ops = vec![
        op(&atlas, "init_position", &["2"]),
        op(&atlas, "position_set_x", &["2", "30"]),
        op(&atlas, "position_set_y", &["2", "40"]),
        op(&atlas, "agent_set_position", &[":other", "2"]),
    ];
    let names = |op: usize, arg: usize| (op < 3 && arg == 1 || op == 3 && arg == 2).then_some("pos2");
    let registers = tidy::Registers::new(&native, &[]);
    let together = write::Together { registers: Some(&registers), ..Default::default() };
    let (text, exact) = write::write_together(&native, &ops, &names, None, &together).unwrap();
    assert!(text.contains("(30, 40)") && text.lines().count() == 1, "{text}");
    let back = read::read_exact(&native, &text, None, &exact).unwrap();
    assert_eq!(native::first_difference(&ops, &back), None, "{text}");
}

fn strict(text: &str) -> Result<Vec<String>, String> {
    let atlas = atlas();
    let mut native = Native::new(&atlas).expect("the fixture has operations");
    native.set_script("pay", vec!["who".into(), "amount".into(), "why".into()]);
    native.set_script_kinds("pay", &[("who".into(), "troop".into()), ("amount".into(), "integer".into()), ("why".into(), "text".into())]);
    native.be_strict(std::iter::empty());
    read::read(&native, text, None).map(|ops| shown(&atlas, &ops)).map_err(|e| e.to_string())
}

#[test]
fn what_stands_between_braces_has_a_value() {
    let error = |text: &str| strict(text).expect_err(text);
    assert!(error("gold = 1\nmessage(\"{gols}\")\n").contains("did you mean `{gold}`"));
    assert!(error("message(\"{nothingAtAll + 1}\")\n").contains("nothingAtAll"));
    assert!(error("gold = 1\nmessage(\"{gold/2}\")\n").contains("`div`"));
    // the game's own marks go on as they are
    for text in ["{playername}", "{man/woman}", "{!}", "{reg3?a:b}", "{s1}"] {
        strict(&format!("message(\"{text}\")\n")).unwrap_or_else(|e| panic!("{text}: {e}"));
    }
    let ops = strict("n = 4\nmessage(\"{n / 2} {n + 1}\")\n").unwrap().join("\n");
    assert!(ops.contains("div") && ops.contains(":n 1"), "{ops}");
}

#[test]
fn a_thing_in_a_text_is_its_name() {
    let ops = strict("message(\"{troop.player} {party.town_6}\")\n").unwrap().join("\n");
    assert!(ops.contains("str_store_troop_name 40 trp_player") && ops.contains("str_store_party_name 41 p_town_6"), "{ops}");
    // and so is what a variable of the game's holds, by its name
    let ops = strict("message(\"{global.g_talk_troop}\")\nmessage(\"{g_talk_troop}\")\n").unwrap().join("\n");
    assert!(ops.contains("str_store_troop_name 40 $g_talk_troop"), "{ops}");
}

#[test]
fn a_call_gives_what_is_asked_for() {
    strict("pay(troop.player, 5, \"for bread\")\n").unwrap();
    // nobody, and what cannot be known, are no mistakes
    strict("pay(-1, global.my_gold, \"x\")\npay(global.my_gold, 1, \"x\")\n").unwrap();
    let error = |text: &str| strict(text).expect_err(text);
    assert!(error("pay(troop.player)\n").contains("takes 3 values"));
    assert!(error("pay(troop.player, 1, \"a\", 2)\n").contains("4 are given"));
    assert!(error("pay(party.town_6, 1, \"a\")\n").contains("is a Troop, and this is a Party"));
    assert!(error("pay(\"x\", 1, \"a\")\n").contains("this is a text"));
    assert!(error("pay(troop.player, 1, 2)\n").contains("this is a number"));
}

#[test]
fn what_may_be_read_too_early_starts_from_nothing() {
    let ops = strict("var n = integer\na = 1\nif a > 5 {\n    n = 3\n}\nmessage(\"{n}\")\n").unwrap();
    assert_eq!(ops[0], "assign :n 0", "{ops:?}");
    let ops = strict("var n = integer\na = 1\nif a > 5 {\n    n = 3\n} else {\n    n = 4\n}\nmessage(\"{n}\")\n").unwrap();
    assert_eq!(ops[0], "assign :a 1", "{ops:?}");
}

#[test]
fn what_a_troop_can_do_is_read_and_given_by_its_name() {
    let ops = strict("a = troop.player.strength\ntroop.player.riding = a\nmessage(\"{a}\")\n").unwrap();
    assert_eq!(ops[0], "store_attribute_level :a trp_player 0");
    assert!(ops[1].starts_with("store_skill_level :") && ops[1].ends_with(" skl_riding trp_player"), "{ops:?}");
    assert!(ops[2].starts_with("store_sub ") && ops[3].starts_with("troop_raise_skill trp_player skl_riding :"), "{ops:?}");
    // gold is given with one operation and taken with another
    let ops = strict("troop.player.gold = 500\n").unwrap().join("\n");
    assert!(ops.contains("troop_add_gold trp_player") && ops.contains("troop_remove_gold trp_player"), "{ops}");
    // only what the kit can do: a level is asked for and never set, and a town has no strength
    strict("troop.player.level = 5\n").unwrap_err();
    strict("party.town_6.strength = 5\n").unwrap_err();
}

#[test]
fn a_loop_goes_over_the_things_it_is_given() {
    let ops = strict("for place in [party.town_6, party.town_7] {\n    message(\"{place.name}\")\n}\n").unwrap().join("\n");
    assert!(ops.contains(" 0 2") && ops.contains("assign :place p_town_6") && ops.contains("assign :place p_town_7"), "{ops}");
    strict("for place in [] {\n    message(\"a\")\n}\n").unwrap_err();
}

#[test]
fn a_named_list_stands_where_it_is_gone_over() {
    let atlas = atlas();
    let mut native = Native::new(&atlas).unwrap();
    native.add_constant("ports", "[party.town_6, party.town_7]").unwrap();
    let read = |text: &str| native::read::read(&native, text, None).map(|ops| shown(&atlas, &ops).join("\n"));
    let ops = read("for port in ports {\n    message(\"in ports\")\n}\n").unwrap();
    assert!(ops.contains("assign :port p_town_7") && ops.contains("in ports"), "{ops}");
    let ops = read("a = party.town_6\nif a in ports {\n    message(\"b\")\n}\n").unwrap();
    assert!(ops.contains("p_town_6") && ops.contains("p_town_7"), "{ops}");
    assert!(native.add_constant("ports", "3").is_err());
    assert!(native.add_constant("docks", "[nobody_here]").is_err());
}

#[test]
fn a_value_keeps_off_what_the_same_screen_shows() {
    let atlas = atlas();
    let native = Native::new(&atlas).unwrap();
    let apart = tidy::Exact::default().avoiding([tidy::Reg::Number(52), tidy::Reg::Number(53)].into());
    let ops = native::read::read_exact(&native, "a = 1\nmessage(\"{a}\")\n", None, &apart).unwrap();
    assert!(shown(&atlas, &ops).join("\n").contains("reg54"));
}

#[test]
fn what_stands_between_two_factions_is_set_as_it_is_asked() {
    let ops = strict("faction.kingdom_1.relation(faction.kingdom_2) = 40\n").unwrap();
    assert_eq!(ops, ["set_relation fac_kingdom_1 fac_kingdom_2 40"]);
    let ops = strict("faction.kingdom_1.relation(faction.kingdom_2) += 5\n").unwrap().join("\n");
    assert!(ops.contains("store_relation ") && ops.contains("val_add ") && ops.contains("set_relation fac_kingdom_1 fac_kingdom_2 :"), "{ops}");
    let ops = strict("a = party.main_party.riding\nmessage(\"{a}\")\n").unwrap();
    assert_eq!(ops[0], "party_get_skill_level :a p_main_party skl_riding");
    let error = strict("troop.player.level = 5\n").unwrap_err();
    assert!(error.contains("can be read, but the game has no way to set it"), "{error}");
}

#[test]
fn a_procedure_that_takes_nothing_is_run_by_its_name() {
    let atlas = atlas();
    let mut native = Native::new(&atlas).unwrap();
    native.set_script("choose_town", Vec::new());
    native.set_script("pay_guard", vec!["much".to_owned()]);
    let ops = native::read::read(&native, "choose_town\n", None).unwrap();
    assert_eq!(shown(&atlas, &ops), ["call_script script_choose_town"]);
    native::read::read(&native, "pay_guard\n", None).unwrap_err();
    native::read::read(&native, "a = 1\na\n", None).unwrap_err();
}

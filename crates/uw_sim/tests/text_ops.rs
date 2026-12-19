//! V05: the 28 `str_*` / text / dialog / tutorial / talk-info kit operations.
//!
//! Every operation has normal, boundary and error-path coverage; the driver
//! table runs each of the 28 names once, pins the 28 names from
//! `docs/bilgi/SIM_EKSIK.md` §7, and cross-checks `supported_ops()` against
//! every `str_*` native in `kit-meta/easy/ops.json` (29/29) plus the 18
//! non-prefix text/message/tutorial/talk_info natives (18/18). Rules the kit
//! does not settle are marked "guess" in `ops.rs` and here.

use std::collections::BTreeSet;

use uw_sim::{op_classes, sim_only_ops, supported_ops, Arg, Op, Seed, SimError, Vm};

mod common;
use common::{local, name, op, sreg};

const NEW_OPS: &[&str] = &[
    "dialog_box", "display_debug_message", "question_box", "send_message_to_url",
    "set_show_messages", "set_tooltip_text", "str_encode_url", "str_store_date",
    "str_store_faction_name_link", "str_store_info_page_name_link", "str_store_party_name_link",
    "str_store_player_face_keys", "str_store_player_username", "str_store_quest_name_link",
    "str_store_server_name", "str_store_server_password", "str_store_troop_face_keys",
    "str_store_troop_name_link", "str_store_welcome_message", "talk_info_set_line",
    "talk_info_set_relation_bar", "talk_info_show", "tutorial_box", "tutorial_message",
    "tutorial_message_set_background", "tutorial_message_set_center_justify",
    "tutorial_message_set_position", "tutorial_message_set_size",
];

/// The 18 non-prefix text/message/tutorial/talk_info natives from
/// `docs/bilgi/SIM_EKSIK.md` §2/§7 (3 were supported before V05, 15 added here).
const TEXT_NON_STR: &[&str] = &[
    "dialog_box", "display_debug_message", "display_log_message", "display_message",
    "question_box", "send_message_to_url", "set_result_string", "set_show_messages",
    "set_tooltip_text", "talk_info_set_line", "talk_info_set_relation_bar", "talk_info_show",
    "tutorial_box", "tutorial_message", "tutorial_message_set_background",
    "tutorial_message_set_center_justify", "tutorial_message_set_position",
    "tutorial_message_set_size",
];

/// `(name, min, max)` arities: kit signatures plus the shorter forms Native and
/// mod code really call (`tutorial_message, -1` at `module_dialogs.py:545`,
/// `send_message_to_url, s0` at `mods/05-persistent-world/module_scripts.py:3830`,
/// `str_store_troop_face_keys, s0, troop` at `module_scripts.py:50730`,
/// one-argument `dialog_box` at `mods/13-catplomacy/module_triggers.py:34`).
const ARITIES: &[(&str, usize, usize)] = &[
    ("dialog_box", 1, 2),
    ("display_debug_message", 1, 2),
    ("question_box", 1, 3),
    ("send_message_to_url", 1, 2),
    ("set_show_messages", 1, 1),
    ("set_tooltip_text", 1, 1),
    ("str_encode_url", 1, 1),
    ("str_store_date", 2, 2),
    ("str_store_faction_name_link", 2, 2),
    ("str_store_info_page_name_link", 2, 2),
    ("str_store_party_name_link", 2, 2),
    ("str_store_player_face_keys", 2, 2),
    ("str_store_player_username", 2, 2),
    ("str_store_quest_name_link", 2, 2),
    ("str_store_server_name", 1, 1),
    ("str_store_server_password", 1, 1),
    ("str_store_troop_face_keys", 2, 3),
    ("str_store_troop_name_link", 2, 2),
    ("str_store_welcome_message", 1, 1),
    ("talk_info_set_line", 2, 2),
    ("talk_info_set_relation_bar", 1, 1),
    ("talk_info_show", 1, 1),
    ("tutorial_box", 1, 2),
    ("tutorial_message", 1, 3),
    ("tutorial_message_set_background", 1, 1),
    ("tutorial_message_set_center_justify", 1, 1),
    ("tutorial_message_set_position", 2, 2),
    ("tutorial_message_set_size", 2, 2),
];

fn i(v: i64) -> Arg {
    Arg::Int(v)
}

// ---- defaults & seed -----------------------------------------------------------------

#[test]
fn default_seed_keeps_every_new_v05_state_neutral() {
    let seeded = Vm::with_seed(Seed::default());
    let plain = Vm::new();
    assert_eq!(seeded.player_usernames, plain.player_usernames);
    assert_eq!(seeded.player_face_keys, plain.player_face_keys);
    assert_eq!(seeded.server_name, plain.server_name);
    assert_eq!(seeded.server_password, plain.server_password);
    assert_eq!(seeded.welcome_message, plain.welcome_message);
    assert_eq!(seeded.string_links, plain.string_links);
    assert_eq!(seeded.dialog_boxes, plain.dialog_boxes);
    assert_eq!(seeded.question_boxes, plain.question_boxes);
    assert_eq!(seeded.debug_messages, plain.debug_messages);
    assert_eq!(seeded.show_messages, plain.show_messages);
    assert_eq!(seeded.tooltip_text, plain.tooltip_text);
    assert_eq!(seeded.url_requests, plain.url_requests);
    assert_eq!(seeded.tutorial_message, plain.tutorial_message);
    assert_eq!(seeded.tutorial_message_background, plain.tutorial_message_background);
    assert_eq!(seeded.tutorial_message_center_justify, plain.tutorial_message_center_justify);
    assert_eq!(seeded.tutorial_message_position, plain.tutorial_message_position);
    assert_eq!(seeded.tutorial_message_size, plain.tutorial_message_size);
    assert_eq!(seeded.talk_info_visible, plain.talk_info_visible);
    assert_eq!(seeded.talk_info_relation_bar, plain.talk_info_relation_bar);
    assert_eq!(seeded.talk_info_lines, plain.talk_info_lines);
    // documented defaults
    assert!(plain.show_messages, "window messages start enabled (0 disables)");
    assert_eq!(plain.tooltip_text, None);
    assert_eq!(plain.tutorial_message, None, "no tutorial message shown yet");
    assert!(!plain.tutorial_message_background, "kit: default is off");
    assert!(!plain.tutorial_message_center_justify);
    assert_eq!(plain.tutorial_message_position, (0, 0));
    assert_eq!(plain.tutorial_message_size, (0, 0));
    assert!(!plain.talk_info_visible);
    assert_eq!(plain.talk_info_relation_bar, None);
    assert!(plain.talk_info_lines.is_empty());
    assert_eq!(plain.player_face_key(0), "", "unseeded player 0 reads empty");
    assert_eq!(Seed::new(), Seed::default());
}

#[test]
fn seed_builders_feed_v05_text_state_and_apply_seed_overwrites() {
    let mut vm = Vm::with_seed(
        Seed::new()
            .player_username(2, "Kaan")
            .player_username(3, "Elif")
            .player_face_keys(2, "face_a", "face_b")
            .profile_face_keys("profile0", "profile0b")
            .server_name("Calradia Server")
            .server_password("secret")
            .welcome_message("Hos geldin"),
    );
    assert_eq!(vm.player_usernames.get(&2).map(String::as_str), Some("Kaan"));
    assert_eq!(vm.player_face_key(2), "face_a");
    assert_eq!(vm.player_face_key(0), "profile0", "player 0 falls back to the profile");
    assert_eq!(vm.player_face_key(9), "", "unseeded non-zero player reads empty");
    assert_eq!(vm.server_name, "Calradia Server");
    assert_eq!(vm.server_password, "secret");
    assert_eq!(vm.welcome_message, "Hos geldin");
    // An explicit player 0 face key wins over the profile fallback.
    vm.apply_seed(Seed::new().player_face_keys(0, "explicit0", "x"));
    assert_eq!(vm.player_face_key(0), "explicit0");
    // apply_seed overwrites the scalar server strings and extends the maps.
    vm.apply_seed(Seed::new().server_name("Yeni Sunucu").server_password("p2").welcome_message("Merhaba"));
    assert_eq!((vm.server_name.as_str(), vm.server_password.as_str(), vm.welcome_message.as_str()), ("Yeni Sunucu", "p2", "Merhaba"));
    assert_eq!(vm.player_usernames.get(&3).map(String::as_str), Some("Elif"), "existing map entry kept");
}

// ---- str_store_date ---------------------------------------------------------------

#[test]
fn str_store_date_follows_native_calendar_and_boundaries() {
    let mut vm = Vm::new();
    let run = |vm: &mut Vm, add: i64| -> String {
        assert!(vm
            .run_ops(&[op("str_store_date", vec![sreg(1), i(add)])])
            .unwrap());
        vm.strings[1].clone()
    };
    assert_eq!(run(&mut vm, 0), "March 23, 1257", "day 0 is 23 March 1257");
    assert_eq!(run(&mut vm, 24 * 8), "March 31, 1257", "8 days later stays in March");
    assert_eq!(run(&mut vm, 24 * 9), "April 1, 1257", "9 days later crosses into April");
    assert_eq!(run(&mut vm, -24), "March 22, 1257", "negative offset steps back one day");
    // the campaign clock itself is added to the offset
    vm.advance_game_hours(48);
    assert_eq!(run(&mut vm, 0), "March 25, 1257", "clock advanced two days");
    assert_eq!(run(&mut vm, 24), "March 26, 1257", "offset on top of the clock");
    // Native's date script treats a year divisible by 4 as leap (1300 included)
    vm.current_hours = 0;
    assert_eq!(run(&mut vm, 15683 * 24), "February 29, 1300", "Julian leap rule like game_get_date_text");
    assert_eq!(run(&mut vm, 15683 * 24 + 24), "March 1, 1300", "day after the leap day");
    assert_eq!(run(&mut vm, 1461 * 24), "March 23, 1261", "four Julian years = 1461 days");
    // the hour offset can come from a register and extremes do not hang
    assert!(vm
        .run_ops(&[
            op("assign", vec![Arg::Reg(3), i(24)]),
            op("str_store_date", vec![sreg(2), Arg::Reg(3)]),
        ])
        .unwrap());
    assert_eq!(vm.strings[2], "March 24, 1257");
    assert!(vm.run_ops(&[op("str_store_date", vec![sreg(4), i(i64::MAX)])]).unwrap());
    assert!(!vm.strings[4].is_empty(), "extreme offset still produces a date");
    // errors: bad destination register, wrong arity
    assert!(matches!(
        vm.run_ops(&[op("str_store_date", vec![sreg(200), i(0)])]),
        Err(SimError::BadTarget { op, .. }) if op == "str_store_date"
    ));
    assert!(matches!(
        vm.run_ops(&[op("str_store_date", vec![i(128), i(0)])]),
        Err(SimError::BadTarget { op, .. }) if op == "str_store_date"
    ));
    assert_eq!(
        vm.run_ops(&[op("str_store_date", vec![sreg(1)])]),
        Err(SimError::BadArity { op: "str_store_date".into(), expected: "2".into(), got: 1 })
    );
}

// ---- clickable name links -----------------------------------------------------------

#[test]
fn name_link_ops_copy_plain_names_and_record_targets() {
    let mut vm = Vm::new();
    vm.troop_names.insert(5, "Lord".into());
    vm.party_names.insert(6, "Koy".into());
    vm.faction_names.insert(7, "Krallik".into());
    vm.quest_names.insert(8, "Gorev".into());
    vm.info_page_names.insert(9, "Sayfa".into());
    assert!(vm.run_ops(&[op("str_store_string", vec![sreg(1), Arg::Text("@eski".into())])]).unwrap());
    let ops = vec![
        op("str_store_troop_name_link", vec![sreg(1), i(5)]),
        op("str_store_party_name_link", vec![sreg(2), i(6)]),
        op("str_store_faction_name_link", vec![sreg(3), i(7)]),
        op("str_store_quest_name_link", vec![sreg(4), i(8)]),
        op("str_store_info_page_name_link", vec![sreg(5), i(9)]),
        // boundary: unseeded ids read empty but still record their target
        op("str_store_troop_name_link", vec![sreg(85), i(404)]),
        op("str_store_party_name_link", vec![sreg(90), i(-1)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(&vm.strings[1..6], &["Lord", "Koy", "Krallik", "Gorev", "Sayfa"]);
    assert_eq!(vm.strings[85], "", "unseeded troop reads empty");
    assert_eq!(vm.strings[90], "", "negative party id reads empty");
    let recorded: Vec<(usize, &str, i64, String)> = vm
        .string_links
        .iter()
        .map(|r| (r.string_register, r.kind, r.target_id, r.name.clone()))
        .collect();
    assert_eq!(recorded, vec![
        (1usize, "troop", 5i64, "Lord".to_owned()),
        (2, "party", 6, "Koy".to_owned()),
        (3, "faction", 7, "Krallik".to_owned()),
        (4, "quest", 8, "Gorev".to_owned()),
        (5, "info_page", 9, "Sayfa".to_owned()),
        (85, "troop", 404, String::new()),
        (90, "party", -1, String::new()),
    ]);
    // errors: a symbolic non-register name is not a string register, and Int(128) is past the pool
    for name_ in [
        "str_store_troop_name_link", "str_store_party_name_link", "str_store_faction_name_link",
        "str_store_quest_name_link", "str_store_info_page_name_link",
    ] {
        assert!(matches!(
            vm.run_ops(&[op(name_, vec![name("not_a_reg"), i(1)])]),
            Err(SimError::BadTarget { op, .. }) if op == name_
        ));
        assert_eq!(
            vm.run_ops(&[op(name_, vec![sreg(1)])]),
            Err(SimError::BadArity { op: name_.to_owned(), expected: "2".into(), got: 1 })
        );
    }
}

// ---- player / server / face-key stores ----------------------------------------------

#[test]
fn player_and_server_stores_read_seed_or_empty() {
    let mut vm = Vm::with_seed(
        Seed::new()
            .player_username(2, "Kaan")
            .player_face_keys(2, "k2a", "k2b")
            .profile_face_keys("profile0", "profile0b")
            .server_name("Sunucu")
            .server_password("parola")
            .welcome_message("Merhaba"),
    );
    let ops = vec![
        op("str_store_player_username", vec![sreg(1), i(2)]),
        op("str_store_player_username", vec![sreg(2), i(7)]), // unseeded -> empty
        op("str_store_server_name", vec![sreg(3)]),
        op("str_store_server_password", vec![sreg(4)]),
        op("str_store_welcome_message", vec![sreg(5)]),
        op("str_store_player_face_keys", vec![sreg(6), i(2)]),
        op("str_store_player_face_keys", vec![sreg(7), i(0)]), // profile fallback
        op("str_store_player_face_keys", vec![sreg(8), i(7)]), // unseeded -> empty
        // boundary: overwrite an existing register and accept the numeric/register form
        op("str_store_string", vec![sreg(3), Arg::Text("@x".into())]),
        op("str_store_server_name", vec![i(3)]),
        op("assign", vec![Arg::Reg(5), i(9)]),
        op("str_store_player_face_keys", vec![Arg::Reg(5), i(2)]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(&vm.strings[1..9], &["Kaan", "", "Sunucu", "parola", "Merhaba", "k2a", "profile0", ""]);
    assert_eq!(vm.strings[9], "k2a", "a register holding 9 names s9");
    // errors
    for name_ in [
        "str_store_player_username", "str_store_server_name", "str_store_server_password",
        "str_store_welcome_message", "str_store_player_face_keys",
    ] {
        let mut args = driver_args(name_);
        args[0] = sreg(200);
        assert!(matches!(
            vm.run_ops(&[op(name_, args)]),
            Err(SimError::BadTarget { op, .. }) if op == name_
        ), "{name_} refuses s200");
    }
    assert_eq!(
        vm.run_ops(&[op("str_store_server_name", vec![sreg(1), i(0)])]),
        Err(SimError::BadArity { op: "str_store_server_name".into(), expected: "1".into(), got: 2 })
    );
}

#[test]
fn str_store_troop_face_keys_round_trips_both_pairs_and_the_optional_alt() {
    let mut vm = Vm::new();
    assert!(vm
        .run_ops(&[
            op("str_store_string", vec![sreg(1), Arg::Text("@first_face".into())]),
            op("str_store_string", vec![sreg(2), Arg::Text("@second_face".into())]),
            op("troop_set_face_keys", vec![i(5), sreg(1)]),
            op("troop_set_face_keys", vec![i(5), sreg(2), i(1)]),
            op("str_store_troop_face_keys", vec![sreg(3), i(5)]),
            op("str_store_troop_face_keys", vec![sreg(4), i(5), i(0)]),
            op("str_store_troop_face_keys", vec![sreg(5), i(5), i(1)]),
            op("str_store_troop_face_keys", vec![sreg(6), i(5), i(7)]),
            op("str_store_troop_face_keys", vec![sreg(7), i(99)]),
            // the copy-out reproduces the Native canvas flow: copy to a new register, set another troop
            op("troop_set_face_keys", vec![i(6), sreg(5)]),
            op("str_store_troop_face_keys", vec![sreg(8), i(6)]),
        ])
        .unwrap());
    assert_eq!(vm.strings[3], "first_face", "omitted alt reads the first pair");
    assert_eq!(vm.strings[4], "first_face", "alt = 0 reads the first pair");
    assert_eq!(vm.strings[5], "second_face", "alt = 1 reads the second pair");
    assert_eq!(vm.strings[6], "second_face", "any non-zero alt reads the second pair");
    assert_eq!(vm.strings[7], "", "unseeded troop reads empty");
    assert_eq!(vm.strings[8], "second_face", "copied pair survives through troop_set_face_keys");
    // errors
    assert!(matches!(
        vm.run_ops(&[op("str_store_troop_face_keys", vec![sreg(200), i(5)])]),
        Err(SimError::BadTarget { op, .. }) if op == "str_store_troop_face_keys"
    ));
    assert_eq!(
        vm.run_ops(&[op("str_store_troop_face_keys", vec![sreg(1)])]),
        Err(SimError::BadArity { op: "str_store_troop_face_keys".into(), expected: ">=2".into(), got: 1 })
    );
    assert_eq!(
        vm.run_ops(&[op("str_store_troop_face_keys", vec![sreg(1), i(5), i(0), i(1)])]),
        Err(SimError::BadArity { op: "str_store_troop_face_keys".into(), expected: "2..=3".into(), got: 4 })
    );
}

// ---- str_encode_url ---------------------------------------------------------------

#[test]
fn str_encode_url_encodes_in_place_preserving_unreserved_and_utf8() {
    let mut vm = Vm::new();
    assert!(vm
        .run_ops(&[
            op("str_store_string", vec![sreg(1), Arg::Text("@Hello World/ü?".into())]),
            op("str_store_string", vec![sreg(2), Arg::Text("@AZaz09-._~".into())]),
            op("str_store_string", vec![sreg(3), Arg::Text("@&=?#%+".into())]),
            op("str_encode_url", vec![sreg(1)]),
            op("str_encode_url", vec![sreg(2)]),
            op("str_encode_url", vec![sreg(3)]),
        ])
        .unwrap());
    assert_eq!(vm.strings[1], "Hello%20World%2F%C3%BC%3F");
    assert_eq!(vm.strings[2], "AZaz09-._~", "unreserved bytes pass through");
    assert_eq!(vm.strings[3], "%26%3D%3F%23%25%2B");
    // empty register stays empty; a second call percent-encodes the '%' again
    assert!(vm.run_ops(&[op("str_encode_url", vec![sreg(20)])]).unwrap());
    assert_eq!(vm.strings[20], "");
    assert!(vm.run_ops(&[op("str_encode_url", vec![sreg(1)])]).unwrap());
    assert_eq!(vm.strings[1], "Hello%2520World%252F%25C3%25BC%253F", "second pass re-encodes '%'");
    // the register can be named by number or by a number register
    assert!(vm
        .run_ops(&[
            op("str_store_string", vec![sreg(4), Arg::Text("@a b".into())]),
            op("assign", vec![Arg::Reg(2), i(4)]),
            op("str_encode_url", vec![Arg::Reg(2)]),
        ])
        .unwrap());
    assert_eq!(vm.strings[4], "a%20b");
    // errors
    assert!(matches!(
        vm.run_ops(&[op("str_encode_url", vec![sreg(200)])]),
        Err(SimError::BadTarget { op, .. }) if op == "str_encode_url"
    ));
    assert_eq!(
        vm.run_ops(&[op("str_encode_url", vec![])]),
        Err(SimError::BadArity { op: "str_encode_url".into(), expected: "1".into(), got: 0 })
    );
}

// ---- dialogs, question boxes, debug messages, tooltip, URL -------------------------

#[test]
fn dialog_and_tutorial_boxes_record_text_title_and_snapshots() {
    let mut vm = Vm::new();
    let ops = vec![
        op("assign", vec![Arg::Reg(0), i(7)]),
        op("str_store_string", vec![sreg(1), Arg::Text("@Merhaba".into())]),
        op("dialog_box", vec![Arg::Text("@{s1}, gold={reg0}".into()), Arg::Text("@Baslik".into())]),
        op("dialog_box", vec![sreg(1)]), // one-arg form: empty title
        op("tutorial_box", vec![Arg::Text("@Eski".into()), Arg::Text("@Egitim".into())]),
        op("tutorial_box", vec![Arg::Name("str_some_id".into())]),
    ];
    assert!(vm.run_ops(&ops).unwrap());
    assert_eq!(vm.dialog_boxes.len(), 4, "dialog_box and tutorial_box share the record");
    assert_eq!(vm.dialog_boxes[0].text, "Merhaba, gold=7", "quick template expanded at call time");
    assert_eq!(vm.dialog_boxes[0].title, "Baslik");
    assert_eq!(vm.dialog_boxes[1].text, "Merhaba", "plain register snapshot");
    assert_eq!(vm.dialog_boxes[1].title, "", "omitted title records empty");
    assert_eq!((vm.dialog_boxes[2].text.as_str(), vm.dialog_boxes[2].title.as_str()), ("Eski", "Egitim"));
    assert_eq!(vm.dialog_boxes[3].text, "str_some_id", "symbolic string id stays its own text (no table)");
    // snapshots do not track later edits
    assert!(vm.run_ops(&[op("str_store_string", vec![sreg(1), Arg::Text("@degisti".into())])]).unwrap());
    assert_eq!(vm.dialog_boxes[1].text, "Merhaba");
    // errors: zero args and too many args
    assert_eq!(
        vm.run_ops(&[op("dialog_box", vec![])]),
        Err(SimError::BadArity { op: "dialog_box".into(), expected: ">=1".into(), got: 0 })
    );
    assert_eq!(
        vm.run_ops(&[op("dialog_box", vec![i(1), i(2), i(3)])]),
        Err(SimError::BadArity { op: "dialog_box".into(), expected: "1..=2".into(), got: 3 })
    );
    assert_eq!(
        vm.run_ops(&[op("tutorial_box", vec![])]),
        Err(SimError::BadArity { op: "tutorial_box".into(), expected: ">=1".into(), got: 0 })
    );
    assert_eq!(
        vm.run_ops(&[op("tutorial_box", vec![i(1), i(2), i(3)])]),
        Err(SimError::BadArity { op: "tutorial_box".into(), expected: "1..=2".into(), got: 3 })
    );
}

#[test]
fn question_box_records_optional_yes_no_and_formatting() {
    let mut vm = Vm::new();
    assert!(vm
        .run_ops(&[
            op("assign", vec![Arg::Reg(1), i(42)]),
            op("str_store_string", vec![sreg(2), Arg::Text("@Devam".into())]),
            op("question_box", vec![Arg::Text("@Emin misin?".into())]),
            op("question_box", vec![Arg::Text("@{s2}? ({reg1})".into()), Arg::Text("@Evet".into())]),
            op("question_box", vec![sreg(2), Arg::Text("@Evet".into()), Arg::Text("@Hayir".into())]),
        ])
        .unwrap());
    assert_eq!(vm.question_boxes.len(), 3);
    let q0 = &vm.question_boxes[0];
    assert_eq!((q0.text.as_str(), q0.yes.as_deref(), q0.no.as_deref()), ("Emin misin?", None, None));
    let q1 = &vm.question_boxes[1];
    assert_eq!(q1.text, "Devam? (42)");
    assert_eq!((q1.yes.as_deref(), q1.no.as_deref()), (Some("Evet"), None));
    let q2 = &vm.question_boxes[2];
    assert_eq!((q2.text.as_str(), q2.yes.as_deref(), q2.no.as_deref()), ("Devam", Some("Evet"), Some("Hayir")));
    assert_eq!(
        vm.run_ops(&[op("question_box", vec![])]),
        Err(SimError::BadArity { op: "question_box".into(), expected: ">=1".into(), got: 0 })
    );
    assert_eq!(
        vm.run_ops(&[op("question_box", vec![i(1), i(2), i(3), i(4)])]),
        Err(SimError::BadArity { op: "question_box".into(), expected: "1..=3".into(), got: 4 })
    );
}

#[test]
fn display_debug_message_uses_its_own_channel_and_default_colour() {
    let mut vm = Vm::new();
    assert!(vm
        .run_ops(&[
            op("assign", vec![Arg::Reg(0), i(3)]),
            op("display_debug_message", vec![Arg::Text("@dbg {reg0}".into())]),
            op("display_debug_message", vec![Arg::Text("@renkli".into()), i(0xFF0000)]),
            op("str_store_string", vec![sreg(4), Arg::Text("@kayit".into())]),
            op("display_debug_message", vec![sreg(4)]),
            op("display_message", vec![Arg::Text("@ekran".into())]),
            op("display_log_message", vec![Arg::Text("@gunluk".into())]),
            op("tutorial_message", vec![Arg::Text("@ipucu".into()), i(1), i(2)]),
        ])
        .unwrap());
    assert_eq!(vm.debug_messages, vec![
        ("dbg 3".to_owned(), 0xFFFFFF),
        ("renkli".to_owned(), 0xFF0000),
        ("kayit".to_owned(), 0xFFFFFF),
    ]);
    assert_eq!(vm.messages, vec![("ekran".to_owned(), 0xFFFFFF)], "debug channel does not leak into messages");
    assert_eq!(vm.log_messages, vec![("gunluk".to_owned(), 0xFFFFFF)], "nor into the log channel");
    assert_eq!(vm.tutorial_message.as_ref().unwrap().text, "ipucu");
    assert_eq!(
        vm.run_ops(&[op("display_debug_message", vec![])]),
        Err(SimError::BadArity { op: "display_debug_message".into(), expected: ">=1".into(), got: 0 })
    );
    assert_eq!(
        vm.run_ops(&[op("display_debug_message", vec![i(1), i(2), i(3)])]),
        Err(SimError::BadArity { op: "display_debug_message".into(), expected: "1..=2".into(), got: 3 })
    );
}

#[test]
fn set_show_messages_tooltip_and_url_record_dispatch_state() {
    let mut vm = Vm::new();
    assert!(vm.show_messages, "messages enabled by default");
    assert!(vm
        .run_ops(&[
            op("set_show_messages", vec![i(0)]),
            op("display_message", vec![Arg::Text("@sessiz".into())]),
            op("set_tooltip_text", vec![Arg::Text("@Ipucu {reg0}".into())]),
            op("assign", vec![Arg::Reg(0), i(9)]),
            op("str_store_string", vec![sreg(2), Arg::Text("@http://example.com/a b".into())]),
            op("send_message_to_url", vec![sreg(2)]),
            op("send_message_to_url", vec![Arg::Text("@http://x/%C3%BC".into()), i(1)]),
            op("send_message_to_url", vec![sreg(2), i(5)]),
            op("set_show_messages", vec![i(1)]),
            op("set_tooltip_text", vec![sreg(2)]),
        ])
        .unwrap());
    assert_eq!(vm.messages, vec![("sessiz".to_owned(), 0xFFFFFF)], "recording is not filtered by the flag (guess)");
    assert!(vm.show_messages, "1 re-enables");
    assert_eq!(vm.url_requests, vec![
        ("http://example.com/a b".to_owned(), false),
        ("http://x/%C3%BC".to_owned(), true),
        ("http://example.com/a b".to_owned(), true),
    ], "omitted encode flag is false, any non-zero flag is true");
    // second set_tooltip_text above snapshotted s2 at call time
    assert_eq!(vm.tooltip_text.as_deref(), Some("http://example.com/a b"));
    assert!(vm
        .run_ops(&[
            op("assign", vec![Arg::Reg(0), i(4)]),
            op("set_show_messages", vec![i(0)]),
            op("set_show_messages", vec![i(7)]),
            op("set_tooltip_text", vec![Arg::Text("@Ipucu {reg0}".into())]),
        ])
        .unwrap());
    assert!(vm.show_messages, "non-zero enables");
    assert_eq!(vm.tooltip_text.as_deref(), Some("Ipucu 4"), "quick template read reg0 at call time");
    for (name_, bad) in [("set_show_messages", vec![]), ("set_tooltip_text", vec![]), ("send_message_to_url", vec![])] {
        assert!(matches!(vm.run_ops(&[op(name_, bad)]), Err(SimError::BadArity { .. })));
    }
    assert_eq!(
        vm.run_ops(&[op("set_show_messages", vec![i(1), i(2)])]),
        Err(SimError::BadArity { op: "set_show_messages".into(), expected: "1".into(), got: 2 })
    );
    assert_eq!(
        vm.run_ops(&[op("set_tooltip_text", vec![i(1), i(2)])]),
        Err(SimError::BadArity { op: "set_tooltip_text".into(), expected: "1".into(), got: 2 })
    );
    assert_eq!(
        vm.run_ops(&[op("send_message_to_url", vec![i(1), i(2), i(3)])]),
        Err(SimError::BadArity { op: "send_message_to_url".into(), expected: "1..=2".into(), got: 3 })
    );
}

// ---- tutorial message and box settings ---------------------------------------------

#[test]
fn tutorial_message_shows_replaces_and_hides_with_minus_one() {
    let mut vm = Vm::new();
    assert!(vm
        .run_ops(&[
            op("tutorial_message_set_background", vec![i(1)]),
            op("tutorial_message_set_position", vec![i(500), i(650)]),
            op("tutorial_message", vec![Arg::Text("@Ilk ipucu".into()), i(0x00FF00), i(10)]),
        ])
        .unwrap());
    let msg = vm.tutorial_message.clone().expect("shown");
    assert_eq!((msg.text.as_str(), msg.color, msg.auto_close_time), ("Ilk ipucu", 0x00FF00, 10));
    // one-argument show form: color and auto_close_time default to 0 (guess)
    assert!(vm.run_ops(&[op("tutorial_message", vec![Arg::Text("@sade".into())])]).unwrap());
    let msg = vm.tutorial_message.clone().unwrap();
    assert_eq!((msg.text.as_str(), msg.color, msg.auto_close_time), ("sade", 0, 0));
    // text can come from a string register; the snapshot does not follow later edits
    assert!(vm
        .run_ops(&[
            op("str_store_string", vec![sreg(5), Arg::Text("@regden".into())]),
            op("tutorial_message", vec![sreg(5), i(-7), i(-1)]),
            op("str_store_string", vec![sreg(5), Arg::Text("@basqa".into())]),
        ])
        .unwrap());
    let msg = vm.tutorial_message.clone().unwrap();
    assert_eq!((msg.text.as_str(), msg.color, msg.auto_close_time), ("regden", -7, -1), "literal colour/time recorded");
    // boundary: string_id = -1 hides through an immediate, a local and a register
    assert!(vm.run_ops(&[op("tutorial_message", vec![i(-1)])]).unwrap());
    assert_eq!(vm.tutorial_message, None);
    assert!(vm.tutorial_message_background, "hiding leaves the box settings alone");
    assert_eq!(vm.tutorial_message_position, (500, 650));
    assert!(vm.run_ops(&[op("tutorial_message", vec![Arg::Text("@tekrar".into())])]).unwrap());
    assert!(vm
        .run_ops(&[
            op("assign", vec![local("sid"), i(-1)]),
            op("tutorial_message", vec![local("sid")]),
        ])
        .unwrap());
    assert_eq!(vm.tutorial_message, None, "a local holding -1 also hides");
    assert!(vm.run_ops(&[op("tutorial_message", vec![Arg::Text("@tekrar".into())])]).unwrap());
    assert!(vm
        .run_ops(&[
            op("assign", vec![Arg::Reg(3), i(-1)]),
            op("tutorial_message", vec![Arg::Reg(3)]),
        ])
        .unwrap());
    assert_eq!(vm.tutorial_message, None, "a register holding -1 also hides");
    // boundary: -2 is not the hide marker; it is a numeric string id like any other
    assert!(vm.run_ops(&[op("tutorial_message", vec![i(-2)])]).unwrap());
    assert!(vm.tutorial_message.is_some(), "only -1 hides");
    // errors
    assert_eq!(
        vm.run_ops(&[op("tutorial_message", vec![])]),
        Err(SimError::BadArity { op: "tutorial_message".into(), expected: ">=1".into(), got: 0 })
    );
    assert_eq!(
        vm.run_ops(&[op("tutorial_message", vec![i(1), i(2), i(3), i(4)])]),
        Err(SimError::BadArity { op: "tutorial_message".into(), expected: "1..=3".into(), got: 4 })
    );
}

#[test]
fn tutorial_settings_record_literals_without_clamping() {
    let mut vm = Vm::new();
    assert!(vm
        .run_ops(&[
            op("tutorial_message_set_position", vec![i(500), i(650)]),
            op("tutorial_message_set_size", vec![i(17), i(17)]),
            op("tutorial_message_set_center_justify", vec![i(-3)]),
            op("tutorial_message_set_background", vec![i(2)]),
        ])
        .unwrap());
    assert_eq!(vm.tutorial_message_position, (500, 650));
    assert_eq!(vm.tutorial_message_size, (17, 17));
    assert!(vm.tutorial_message_center_justify, "not 0 means centered");
    assert!(vm.tutorial_message_background, "1 = on; non-zero enables");
    // negative and large coordinates/literals are stored verbatim (no clamp stated by the kit)
    assert!(vm
        .run_ops(&[
            op("tutorial_message_set_position", vec![i(-10), i(i64::MAX)]),
            op("tutorial_message_set_size", vec![i(-1), i(0)]),
            op("tutorial_message_set_center_justify", vec![i(0)]),
            op("tutorial_message_set_background", vec![i(0)]),
        ])
        .unwrap());
    assert_eq!(vm.tutorial_message_position, (-10, i64::MAX));
    assert_eq!(vm.tutorial_message_size, (-1, 0));
    assert!(!vm.tutorial_message_center_justify);
    assert!(!vm.tutorial_message_background, "0 turns the background off again");
    for (name_, max) in [
        ("tutorial_message_set_position", 2usize),
        ("tutorial_message_set_size", 2),
        ("tutorial_message_set_center_justify", 1),
        ("tutorial_message_set_background", 1),
    ] {
        let too_few: Vec<Arg> = (0..max - 1).map(|_| i(0)).collect();
        assert!(matches!(vm.run_ops(&[op(name_, too_few)]), Err(SimError::BadArity { .. })), "{name_} too few");
        let too_many: Vec<Arg> = (0..max + 1).map(|_| i(0)).collect();
        assert!(matches!(vm.run_ops(&[op(name_, too_many)]), Err(SimError::BadArity { .. })), "{name_} too many");
    }
}

// ---- talk info ---------------------------------------------------------------------

#[test]
fn talk_info_state_records_visibility_relation_range_and_lines() {
    let mut vm = Vm::new();
    assert!(!vm.talk_info_visible);
    assert!(vm
        .run_ops(&[
            op("talk_info_show", vec![i(1)]),
            op("talk_info_set_relation_bar", vec![i(-100)]),
            op("str_store_string", vec![sreg(61), Arg::Text("@Lord Test".into())]),
            op("str_store_string", vec![sreg(62), Arg::Text("@Relation: 50".into())]),
            op("talk_info_set_line", vec![i(0), sreg(61)]),
            op("talk_info_set_line", vec![i(1), sreg(62)]),
            op("talk_info_set_line", vec![i(3), i(62)]), // register named by number
        ])
        .unwrap());
    assert!(vm.talk_info_visible, "non-zero shows");
    assert_eq!(vm.talk_info_relation_bar, Some(-100), "-100 is the inclusive lower bound");
    assert_eq!(vm.talk_info_lines.get(&0).map(String::as_str), Some("Lord Test"));
    assert_eq!(vm.talk_info_lines.get(&1).map(String::as_str), Some("Relation: 50"));
    assert_eq!(vm.talk_info_lines.get(&3).map(String::as_str), Some("Relation: 50"));
    // snapshots: later edits to the string register do not change recorded lines
    assert!(vm
        .run_ops(&[
            op("str_store_string", vec![sreg(61), Arg::Text("@degisti".into())]),
            op("talk_info_set_line", vec![i(1), sreg(61)]),
            op("talk_info_set_relation_bar", vec![i(100)]),
            op("talk_info_set_relation_bar", vec![i(101)]),
        ])
        .unwrap());
    assert_eq!(vm.talk_info_lines.get(&1).map(String::as_str), Some("degisti"), "line 1 replaced");
    assert_eq!(vm.talk_info_lines.get(&3).map(String::as_str), Some("Relation: 50"), "Int(62) named s62 on line 3");
    assert_eq!(vm.talk_info_lines.get(&162), None, "no phantom line 162");
    assert_eq!(vm.talk_info_relation_bar, None, "101 is invalid and hides the bar");
    assert!(vm.run_ops(&[op("talk_info_set_relation_bar", vec![i(0)])]).unwrap());
    assert_eq!(vm.talk_info_relation_bar, Some(0));
    assert!(vm.run_ops(&[op("talk_info_set_relation_bar", vec![i(-101)])]).unwrap());
    assert_eq!(vm.talk_info_relation_bar, None, "-101 is invalid and hides the bar");
    assert!(vm.run_ops(&[op("talk_info_show", vec![i(0)])]).unwrap());
    assert!(!vm.talk_info_visible, "0 hides");
    // errors: s200 / literal text are not string registers; arity checks
    assert!(matches!(
        vm.run_ops(&[op("talk_info_set_line", vec![i(0), sreg(200)])]),
        Err(SimError::BadTarget { op, .. }) if op == "talk_info_set_line"
    ));
    assert!(matches!(
        vm.run_ops(&[op("talk_info_set_line", vec![i(0), Arg::Text("@literal".into())])]),
        Err(SimError::BadTarget { op, .. }) if op == "talk_info_set_line"
    ));
    assert_eq!(
        vm.run_ops(&[op("talk_info_set_line", vec![i(0)])]),
        Err(SimError::BadArity { op: "talk_info_set_line".into(), expected: "2".into(), got: 1 })
    );
    assert_eq!(
        vm.run_ops(&[op("talk_info_set_line", vec![i(0), sreg(1), i(2)])]),
        Err(SimError::BadArity { op: "talk_info_set_line".into(), expected: "2".into(), got: 3 })
    );
    assert_eq!(
        vm.run_ops(&[op("talk_info_show", vec![])]),
        Err(SimError::BadArity { op: "talk_info_show".into(), expected: "1".into(), got: 0 })
    );
    assert_eq!(
        vm.run_ops(&[op("talk_info_set_relation_bar", vec![i(0), i(1)])]),
        Err(SimError::BadArity { op: "talk_info_set_relation_bar".into(), expected: "1".into(), got: 2 })
    );
}

// ---- driver table, arity, flags, cross-checks ---------------------------------------

fn driver_args(name: &str) -> Vec<Arg> {
    match name {
        "dialog_box" | "tutorial_box" => vec![Arg::Text("@Body".into()), Arg::Text("@Title".into())],
        "display_debug_message" => vec![Arg::Text("@Debug".into()), i(0xFFFFFF)],
        "question_box" => vec![Arg::Text("@Q".into()), Arg::Text("@Yes".into()), Arg::Text("@No".into())],
        "send_message_to_url" => vec![Arg::Text("@http://localhost".into()), i(0)],
        "set_show_messages" | "tutorial_message_set_background"
        | "tutorial_message_set_center_justify" | "talk_info_show" => vec![i(1)],
        "set_tooltip_text" => vec![Arg::Text("@Tip".into())],
        "str_encode_url" => vec![sreg(1)],
        "str_store_date" => vec![sreg(1), i(0)],
        "str_store_faction_name_link" | "str_store_info_page_name_link"
        | "str_store_party_name_link" | "str_store_quest_name_link"
        | "str_store_troop_name_link" => vec![sreg(1), i(1)],
        "str_store_player_face_keys" | "str_store_player_username" => vec![sreg(1), i(0)],
        "str_store_server_name" | "str_store_server_password" | "str_store_welcome_message" => {
            vec![sreg(1)]
        }
        "str_store_troop_face_keys" => vec![sreg(1), i(1), i(0)],
        "talk_info_set_line" => vec![i(0), sreg(1)],
        "talk_info_set_relation_bar" => vec![i(0)],
        "tutorial_message" => vec![Arg::Text("@Hint".into()), i(0xFFFFFF), i(3)],
        "tutorial_message_set_position" | "tutorial_message_set_size" => vec![i(100), i(200)],
        other => panic!("no driver args for {other}"),
    }
}

fn expected_exact(n: usize) -> &'static str {
    match n {
        1 => "1",
        2 => "2",
        3 => "3",
        _ => "exact",
    }
}

#[test]
fn all_28_v05_ops_are_supported_classified_and_execute_through_the_driver() {
    assert_eq!(NEW_OPS.len(), 28, "SIM_EKSIK V05 list size");
    let unique: BTreeSet<&str> = NEW_OPS.iter().copied().collect();
    assert_eq!(unique.len(), NEW_OPS.len(), "no duplicate names");
    let mut classified: BTreeSet<&str> = BTreeSet::new();
    for (label, ops) in op_classes() {
        if *label == "text_messages" {
            assert_eq!(ops.len(), 28, "text_messages class size");
        }
        classified.extend(ops.iter().copied());
    }
    assert_eq!(op_classes().len(), 35, "35 classes");
    assert_eq!(classified.len(), 1061, "the 35 classes classify 1061 names");
    for name in NEW_OPS {
        assert!(supported_ops().contains(name), "{name} is in supported_ops()");
        assert!(classified.contains(name), "{name} is classified for uw sim --list");
        let mut vm = Vm::new();
        let result = vm.run_ops(&[op(name, driver_args(name))]);
        assert_eq!(result, Ok(true), "{name} driver call: {result:?}");
    }
    assert_eq!(sim_only_ops(), &["str_store_result_string"]);
}

#[test]
fn optional_arity_forms_all_execute() {
    let forms: &[(&str, Vec<Vec<Arg>>)] = &[
        ("dialog_box", vec![
            vec![Arg::Text("@Body".into())],
            vec![Arg::Text("@Body".into()), Arg::Text("@Title".into())],
        ]),
        ("tutorial_box", vec![
            vec![Arg::Text("@Body".into())],
            vec![Arg::Text("@Body".into()), Arg::Text("@Title".into())],
        ]),
        ("question_box", vec![
            vec![Arg::Text("@Q".into())],
            vec![Arg::Text("@Q".into()), Arg::Text("@Y".into())],
            vec![Arg::Text("@Q".into()), Arg::Text("@Y".into()), Arg::Text("@N".into())],
        ]),
        ("send_message_to_url", vec![
            vec![Arg::Text("@http://x".into())],
            vec![Arg::Text("@http://x".into()), i(1)],
        ]),
        ("display_debug_message", vec![
            vec![Arg::Text("@D".into())],
            vec![Arg::Text("@D".into()), i(0xFFFFFF)],
        ]),
        ("tutorial_message", vec![
            vec![i(-1)],
            vec![Arg::Text("@H".into())],
            vec![Arg::Text("@H".into()), i(1)],
            vec![Arg::Text("@H".into()), i(1), i(5)],
        ]),
        ("str_store_troop_face_keys", vec![
            vec![sreg(1), i(1)],
            vec![sreg(1), i(1), i(1)],
        ]),
    ];
    let mut vm = Vm::new();
    for (name, arg_lists) in forms {
        for args in arg_lists {
            let result = vm.run_ops(&[op(name, args.clone())]);
            assert_eq!(result, Ok(true), "{name} with {} args: {result:?}", args.len());
        }
    }
}

#[test]
fn wrong_arity_is_refused_for_every_v05_op() {
    assert_eq!(ARITIES.len(), 28);
    for name in NEW_OPS {
        let (_, min, max) = *ARITIES.iter().find(|(n, _, _)| n == name).expect("arity row");
        // too few: min - 1 args
        if min > 0 {
            let got = min - 1;
            let expected = if min == max {
                expected_exact(min)
            } else {
                match min {
                    1 => ">=1",
                    2 => ">=2",
                    3 => ">=3",
                    _ => ">=N",
                }
            };
            let mut vm = Vm::new();
            let args: Vec<Arg> = (0..got).map(|_| i(0)).collect();
            assert_eq!(
                vm.run_ops(&[op(name, args)]),
                Err(SimError::BadArity { op: (*name).to_owned(), expected, got }),
                "{name} too few args"
            );
        }
        // too many: max + 1 args
        let got = max + 1;
        let expected = if min == max {
            expected_exact(max)
        } else {
            match (min, max) {
                (1, 2) => "1..=2",
                (1, 3) => "1..=3",
                (2, 3) => "2..=3",
                _ => "range",
            }
        };
        let mut vm = Vm::new();
        let args: Vec<Arg> = (0..got).map(|_| i(0)).collect();
        assert_eq!(
            vm.run_ops(&[op(name, args)]),
            Err(SimError::BadArity { op: (*name).to_owned(), expected, got }),
            "{name} too many args"
        );
    }
}

#[test]
fn neg_and_this_or_next_are_refused_on_every_v05_statement_ops() {
    for name in NEW_OPS {
        let mut vm = Vm::new();
        assert_eq!(
            vm.run_ops(&[Op::neg(*name, driver_args(name))]),
            Err(SimError::BadTarget { op: (*name).to_owned(), arg: "neg".into() }),
            "{name} refuses neg"
        );
        let mut vm = Vm::new();
        assert_eq!(
            vm.run_ops(&[Op::or(*name, driver_args(name))]),
            Err(SimError::BadTarget { op: (*name).to_owned(), arg: "this_or_next".into() }),
            "{name} refuses this_or_next"
        );
    }
}

#[test]
fn every_kit_str_and_text_native_is_now_supported() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../kit-meta/easy/ops.json");
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let mut kit_natives: Vec<String> = Vec::new();
    for line in text.lines() {
        let line = line.trim_start();
        if let Some(rest) = line.strip_prefix("\"native\": \"") {
            if let Some(end) = rest.find('"') {
                kit_natives.push(rest[..end].to_owned());
            }
        }
    }
    let kit_str: Vec<&String> = kit_natives.iter().filter(|n| n.starts_with("str_")).collect();
    assert_eq!(kit_str.len(), 29, "kit has 29 str_* natives");
    let missing_str: Vec<&&String> = kit_str.iter().filter(|n| !supported_ops().contains(&n.as_str())).collect();
    assert!(missing_str.is_empty(), "unsupported str_* kit natives remain: {missing_str:?}");
    assert_eq!(TEXT_NON_STR.len(), 18, "the 18 non-prefix text/message/tutorial/talk_info natives");
    for n in TEXT_NON_STR {
        assert!(kit_natives.iter().any(|k| k == n), "{n} is a kit native");
        assert!(supported_ops().contains(n), "{n} is supported");
    }
    for n in NEW_OPS {
        assert!(kit_natives.iter().any(|k| k == n), "{n} is a kit native (not sim-only)");
    }
    assert_eq!(sim_only_ops(), &["str_store_result_string"]);
}

#[test]
fn new_ops_match_sim_eksik_section_7_exactly() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/bilgi/SIM_EKSIK.md");
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let section = text
        .split_once("## 7. V05")
        .and_then(|(_, rest)| rest.split_once("\n## 8."))
        .map(|(sec, _)| sec)
        .expect("SIM_EKSIK section 7");
    let in_block = section
        .split_once("```text")
        .and_then(|(_, rest)| rest.split_once("```"))
        .map(|(b, _)| b)
        .expect("code block");
    let listed: BTreeSet<&str> = in_block
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .filter_map(|l| l.split(':').next())
        .collect();
    let ours: BTreeSet<&str> = NEW_OPS.iter().copied().collect();
    assert_eq!(listed.len(), 28, "SIM_EKSIK §7 lists 28 missing ops");
    assert_eq!(listed, ours, "the implemented V05 list equals SIM_EKSIK §7");
}

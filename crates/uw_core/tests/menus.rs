//! Menus (`menu NAME { … }`) and options added to a kit menu (`extend menu.<name> { option … }`): the kit's
//! `game_menus` records, built from general parts (text with values, a condition, a block).

use uw_core::{Arg, Op};

mod common;
use common::{lower_err, lower_ok};

fn has(ops: &[Op], name: &str) -> bool {
    ops.iter().any(|op| op.name == name)
}

#[test]
fn a_menu_is_a_record_whose_text_holes_are_filled_when_it_opens() {
    let lowered = lower_ok(&[(
        "camp",
        "var nights = 0\nmenu site {\n  text = \"Nights: {nights}\"\n  on enter {\n    nights += 0\n  }\n  option rest \"Rest ({nights})\" when nights < 10 {\n    nights += 1\n  }\n  option leave \"Leave\" {\n    nights = 0\n  }\n}\nfn open() {\n  site.jump()\n}\n",
    )]);
    let menu = &lowered.menus[0];
    assert_eq!(menu.name, "uw_camp_site");
    assert!(menu.text.starts_with("Nights: {reg"), "{}", menu.text);
    assert!(
        !menu.text.starts_with('@'),
        "a record text is not a quick string"
    );
    // the modder's enter code runs first, then the hole is filled
    let fill = menu
        .enter
        .iter()
        .position(|op| op.name == "assign" && matches!(op.args.first(), Some(Arg::Reg(_))));
    let own = menu.enter.iter().position(|op| op.name == "val_add");
    assert!(own < fill, "{:?}", menu.enter);
    let ids: Vec<&str> = menu.options.iter().map(|o| o.id.as_str()).collect();
    assert_eq!(ids, ["uw_camp_rest", "uw_camp_leave"]);
    assert!(
        has(&menu.options[0].condition, "lt") || has(&menu.options[0].condition, "ge"),
        "`when nights < 10` is the condition: {:?}",
        menu.options[0].condition
    );
    assert!(
        menu.options[0].text.contains("{reg"),
        "option text shows a value"
    );
    assert!(has(&menu.options[0].consequence, "val_add"));
    assert!(menu.options[1].condition.is_empty());
    let (_, open) = lowered
        .scripts
        .iter()
        .find(|(name, _)| name.ends_with("open"))
        .unwrap();
    assert!(
        open.iter().any(
            |op| op.name == "jump_to_menu" && op.args == [Arg::Name("mnu_uw_camp_site".into())]
        ),
        "{open:?}"
    );
}

#[test]
fn extend_adds_options_to_a_kit_menu() {
    let lowered = lower_ok(&[(
        "a",
        "extend menu.start_phase_2 {\n  option skip \"Skip\" {\n    display.message(\"skipped\")\n  }\n}\n",
    )]);
    let (menu, option) = &lowered.menu_options[0];
    assert_eq!(menu, "start_phase_2");
    assert_eq!(option.id, "uw_a_skip");
    assert!(has(&option.consequence, "display_message"));
    let err = lower_err(&[("a", "extend menu.nowhere {\n  option x \"X\" {\n  }\n}\n")]);
    assert!(err.contains("the kit has no menu 'nowhere'"), "{err}");
}

#[test]
fn a_menu_without_flags_writes_the_defaults() {
    let lowered = lower_ok(&[("a", "menu m {\n  text = \"T\"\n}\n")]);
    let menu = &lowered.menus[0];
    assert_eq!(menu.flags, 0);
    assert_eq!(menu.mesh, "none");
    // an unknown flag word and an unknown mesh are compile errors, never invented numbers or names
    let err = lower_err(&[(
        "a",
        "menu m {\n  text = \"T\"\n  flags = mnf.nonsense\n}\n",
    )]);
    assert!(err.contains("`flags` takes the kit's `mnf_*` menu flags"), "{err}");
    let err = lower_err(&[("a", "menu m {\n  text = \"T\"\n  mesh_name = mesh.nope\n}\n")]);
    assert!(err.contains("`mesh_name` takes one of the kit's meshes"), "{err}");
}

#[test]
fn menu_mistakes_are_named() {
    let err = lower_err(&[("a", "menu m {\n  option x \"X\" {\n  }\n}\n")]);
    assert!(err.contains("a menu needs its text"), "{err}");
    let err = lower_err(&[("a", "menu m {\n  text = \"\"\n}\n")]);
    assert!(err.contains("cannot be empty"), "{err}");
    let err = lower_err(&[("a", "menu m {\n  text = \"T\"\n  on load {\n  }\n}\n")]);
    assert!(err.contains("one event, `on enter"), "{err}");
}

#[test]
fn std_function_called_only_from_menu_option_dialog_or_scene_prop_is_kept() {
    let from_menu = lower_ok(&[(
        "a",
        "var b: ui\nmenu m {\n  text = \"T\"\n  option open \"Open\" {\n    b = ui.panel(0.1, 0.1, 0.5, 0.5)\n  }\n}\n",
    )]);
    assert!(
        from_menu
            .scripts
            .iter()
            .any(|(name, _)| name == "uw_ui_panel"),
        "menu option consequence must keep std ui.panel: {:?}",
        from_menu.scripts.iter().map(|(n, _)| n).collect::<Vec<_>>()
    );

    let from_extend = lower_ok(&[(
        "a",
        "var b: ui\nextend menu.start_phase_2 {\n  option open \"Open\" {\n    b = ui.panel(0.1, 0.1, 0.5, 0.5)\n  }\n}\n",
    )]);
    assert!(
        from_extend
            .scripts
            .iter()
            .any(|(name, _)| name == "uw_ui_panel")
    );

    let from_dialog = lower_ok(&[(
        "a",
        "var b: ui\nreply start -> close_window \"Hi\" {\n  b = ui.panel(0.1, 0.1, 0.5, 0.5)\n}\n",
    )]);
    assert!(
        from_dialog
            .scripts
            .iter()
            .any(|(name, _)| name == "uw_ui_panel")
    );

    let from_override = lower_ok(&[(
        "a",
        "var b: ui\noverride menu.camp {\n  b = ui.panel(0.1, 0.1, 0.5, 0.5)\n}\n",
    )]);
    assert!(
        from_override
            .scripts
            .iter()
            .any(|(name, _)| name == "uw_ui_panel")
    );
}

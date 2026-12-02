//! A0.6 register pool verification (`kit-meta/registers.toml` + `py/registers.py`, U8):
//! UW numeric, string, and position pools must never overlap Native's used registers or
//! U8-forbidden registers (`s64..s67`, `pos63`), and dialog text lowering never clobbers `{s65}`.

use std::fs;
use std::path::Path;

use uw_core::lower::CoreData;

mod common;
use common::{lower_err, lower_ok};

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

#[test]
fn uw_register_pools_never_overlap_native_or_forbidden_registers() {
    let data = CoreData::builtin().expect("load builtin CoreData");
    let regs = &data.registers;

    assert!(!regs.numeric.uw_pool.is_empty());
    assert!(!regs.string.uw_pool.is_empty());
    assert!(!regs.position.uw_pool.is_empty());

    for &n in &regs.numeric.uw_pool {
        assert!(!regs.numeric.native_used.contains(&n), "reg{n} is used by Native");
    }
    for &s in &regs.string.uw_pool {
        assert!(!regs.string.native_used.contains(&s), "s{s} is used by Native");
        assert!(!regs.string.forbidden.contains(&s), "s{s} is U8-forbidden");
        assert!(!(64..=67).contains(&s), "s{s} is in banned s64..s67 dialog range");
    }
    for &p in &regs.position.uw_pool {
        assert!(!regs.position.native_used.contains(&p), "pos{p} is used by Native");
        assert!(!regs.position.forbidden.contains(&p), "pos{p} is U8-forbidden");
        assert_ne!(p, 63, "pos63 is banned by U8");
    }
}

#[test]
fn dialog_talk_and_many_texts_never_emit_s64_to_s67_or_pos63() {
    let src = r#"
var t1: text = "One"
var t2: text = "Two"
var t3: text = "Three"
var t4: text = "Four"
var t5: text = "Five"

talk start -> close_window "Greetings, {t1} {t2} {t3} {t4} {t5}!" when player.gold >= 0 {
    t1 = "Updated"
}
"#;
    let lowered = lower_ok(&[("dlg", src)]);
    let check_ops = |ops: &[uw_core::Op]| {
        for op in ops {
            for arg in &op.args {
                let text = match arg {
                    uw_core::Arg::Name(s) | uw_core::Arg::Text(s) => s.as_str(),
                    _ => continue,
                };
                for banned in ["s64", "s65", "s66", "s67", "pos63"] {
                    assert!(!text.contains(banned), "op `{}` emitted banned register `{banned}` in {arg:?}", op.name);
                }
            }
        }
    };
    for (_, ops) in &lowered.scripts {
        check_ops(ops);
    }
    for (_, ops) in &lowered.script_appends {
        check_ops(ops);
    }
    for d in &lowered.dialog_lines {
        for banned in ["s64", "s65", "s66", "s67"] {
            assert!(!d.text.contains(banned), "dialog text emitted banned register `{banned}`: {}", d.text);
        }
        check_ops(&d.condition);
        check_ops(&d.consequence);
    }
}

#[test]
fn text_with_more_string_substitutions_than_pool_size_is_rejected() {
    let src = r#"
var t1: text = "One"
var t2: text = "Two"
var t3: text = "Three"
var t4: text = "Four"
var t5: text = "Five"
var t6: text = "Six"

on game.start {
    display.message("{t1} {t2} {t3} {t4} {t5} {t6}")
}
"#;
    let err = lower_err(&[("too_many_str", src)]);
    assert!(
        err.contains("at most 5 text values"),
        "expected string register pool overflow error, got: {err}"
    );
}

#[test]
fn registers_scanner_rejects_missing_or_empty_kit_without_overwriting() {
    let root = Path::new(ROOT);
    let tmp_dir = std::env::temp_dir().join(format!("uw-reg-empty-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp_dir);
    fs::create_dir_all(&tmp_dir).unwrap();
    let out = tmp_dir.join("registers.toml");
    let sentinel = "# sentinel metadata\n";
    fs::write(&out, sentinel).unwrap();

    let py = if cfg!(windows) { "python" } else { "python3" };

    // Empty kit directory (no module_*.py)
    let status_empty = std::process::Command::new(py)
        .arg(root.join("py/registers.py"))
        .arg(&tmp_dir)
        .arg(&out)
        .status()
        .expect("run py/registers.py on empty dir");
    assert!(!status_empty.success(), "empty kit dir must fail");
    assert_eq!(fs::read_to_string(&out).unwrap(), sentinel, "existing file must not be overwritten");

    // Missing kit directory
    let missing = tmp_dir.join("does_not_exist");
    let status_missing = std::process::Command::new(py)
        .arg(root.join("py/registers.py"))
        .arg(&missing)
        .arg(&out)
        .status()
        .expect("run py/registers.py on missing dir");
    assert!(!status_missing.success(), "missing kit dir must fail");
    assert_eq!(fs::read_to_string(&out).unwrap(), sentinel, "existing file must not be overwritten");

    let _ = fs::remove_dir_all(&tmp_dir);
}

#[test]
fn registers_toml_matches_fresh_scanner_when_kit_is_present() {
    let root = Path::new(ROOT);
    let kit = root.join("Module_system 1.171");
    if !kit.is_dir() {
        println!("note: skipping registers scanner check (no {})", kit.display());
        return;
    }
    let committed = fs::read_to_string(root.join("kit-meta/registers.toml")).expect("read registers.toml");
    let tmp = std::env::temp_dir().join(format!("uw-registers-{}.toml", std::process::id()));
    let py = if cfg!(windows) { "python" } else { "python3" };
    let status = std::process::Command::new(py)
        .arg(root.join("py/registers.py"))
        .arg(&kit)
        .arg(&tmp)
        .status()
        .expect("run py/registers.py");
    assert!(status.success(), "py/registers.py failed");
    let fresh = fs::read_to_string(&tmp).unwrap();
    let _ = fs::remove_file(&tmp);
    assert_eq!(
        committed.replace("\r\n", "\n"),
        fresh.replace("\r\n", "\n"),
        "kit-meta/registers.toml is stale; re-run `python py/registers.py`"
    );
}

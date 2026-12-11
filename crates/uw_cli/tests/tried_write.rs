//! `uw tried <name> pass|fail "<note>"` — the CHECKUP write path (SAL-D13 /
//! ROADMAP L-K3): one formatted line appended to a CHECKUP *copy* in a temp
//! folder (never the real `docs/CHECKUP.md`), owner's text kept byte for
//! byte, and every failure proven to change nothing (data-loss rule 1: the
//! write is atomic temp + rename, so a refused run leaves the file — and any
//! stray temp — exactly as found).

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn temp_repo(tag: &str, checkup: &[u8]) -> PathBuf {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!(
        "uw_tried_write_{tag}_{}_{}",
        std::process::id(),
        N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("docs")).unwrap();
    std::fs::write(dir.join("docs/CHECKUP.md"), checkup).unwrap();
    dir
}

fn tried(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_uw"))
        .arg("tried")
        .args(args)
        .current_dir(dir)
        .env("UW_NO_AUTO_SETUP", "1")
        .env("UW_NO_SELF_UPDATE", "1")
        .output()
        .expect("uw runs")
}

fn shown(out: &Output) -> String {
    let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&out.stderr));
    text
}

const TEMP_NAME: &str = "CHECKUP.md.uw-tried-tmp";

#[test]
fn appends_one_formatted_line_and_keeps_the_owners_text() {
    let original = "# Oyunda denenecekler\n\n- **Sonuç:** elle yazılmış satır\n";
    let dir = temp_repo("append", original.as_bytes());
    let out = tried(&dir, &["mill", "fail", "seçenek yok"]);
    assert!(out.status.success(), "recording succeeds:\n{}", shown(&out));
    assert!(
        shown(&out).contains("- tried mill (fail): seçenek yok"),
        "{}",
        shown(&out)
    );
    let after = std::fs::read_to_string(dir.join("docs/CHECKUP.md")).unwrap();
    assert_eq!(
        after,
        format!("{original}- tried mill (fail): seçenek yok\n")
    );
    assert!(
        !dir.join("docs").join(TEMP_NAME).exists(),
        "no temp is left behind"
    );

    // A second recording lands after the first, still touching nothing else.
    let out = tried(&dir, &["mill", "pass", "seçenek göründü"]);
    assert!(out.status.success(), "{}", shown(&out));
    let after = std::fs::read_to_string(dir.join("docs/CHECKUP.md")).unwrap();
    assert_eq!(
        after,
        format!(
            "{original}- tried mill (fail): seçenek yok\n- tried mill (pass): seçenek göründü\n"
        )
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn finds_checkup_upward_and_honours_file_flag() {
    let dir = temp_repo("upward", b"# trials\n");
    let deep = dir.join("examples/probes/deep");
    std::fs::create_dir_all(&deep).unwrap();
    let out = tried(&deep, &["hook_probe", "pass", "I tuşu çalıştı"]);
    assert!(out.status.success(), "found upward:\n{}", shown(&out));
    assert_eq!(
        std::fs::read_to_string(dir.join("docs/CHECKUP.md")).unwrap(),
        "# trials\n- tried hook_probe (pass): I tuşu çalıştı\n"
    );

    // --file writes where it is told, relative to the current folder.
    std::fs::write(dir.join("elsewhere.md"), b"# other\n").unwrap();
    let out = tried(
        &dir,
        &["window", "fail", "düğme yok", "--file", "elsewhere.md"],
    );
    assert!(out.status.success(), "{}", shown(&out));
    assert_eq!(
        std::fs::read_to_string(dir.join("elsewhere.md")).unwrap(),
        "# other\n- tried window (fail): düğme yok\n"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_blocked_temp_changes_nothing() {
    // The stray temp makes create_new refuse: the run fails, the CHECKUP
    // copy stays byte-identical and the stray is not written through.
    let original = "# trials\n- **Sonuç:** dokunma\n".as_bytes();
    let dir = temp_repo("blocked", original);
    std::fs::write(
        dir.join("docs").join(TEMP_NAME),
        b"stray from an earlier run\n",
    )
    .unwrap();
    let out = tried(&dir, &["mill", "pass", "ok"]);
    assert!(
        !out.status.success(),
        "a blocked temp must fail:\n{}",
        shown(&out)
    );
    assert_eq!(
        std::fs::read(dir.join("docs/CHECKUP.md")).unwrap(),
        original.to_vec()
    );
    assert_eq!(
        std::fs::read_to_string(dir.join("docs").join(TEMP_NAME)).unwrap(),
        "stray from an earlier run\n"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn refused_recordings_change_nothing() {
    let original = b"# trials\n\xff\xfe not utf-8\n";
    let dir = temp_repo("refused", original);
    let checkup = dir.join("docs/CHECKUP.md");

    // Non-UTF-8 target: the read fails before any temp exists.
    let out = tried(&dir, &["mill", "pass", "ok"]);
    assert!(!out.status.success(), "{}", shown(&out));
    assert_eq!(std::fs::read(&checkup).unwrap(), original.to_vec());
    assert!(!dir.join("docs").join(TEMP_NAME).exists());

    // Bad outcome / missing note / unknown option: refused at parse time.
    // (Checked against a clean copy too, so only the refusal can explain
    // the unchanged bytes.)
    std::fs::write(&checkup, b"# trials\n").unwrap();
    for args in [
        &["mill", "passed", "ok"][..],
        &["mill", "pass"][..],
        &["mill", "pass", "ok", "--bogus"][..],
        &["", "pass", "ok"][..],
    ] {
        let out = tried(&dir, args);
        assert!(!out.status.success(), "refused: {args:?}\n{}", shown(&out));
        assert_eq!(
            std::fs::read(&checkup).unwrap(),
            b"# trials\n",
            "unchanged after {args:?}"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_missing_file_target_is_created_by_nobody() {
    let dir = temp_repo("missing", b"# trials\n");
    let target = dir.join("docs/NOPE.md");
    let out = tried(&dir, &["mill", "pass", "ok", "--file", "docs/NOPE.md"]);
    assert!(!out.status.success(), "{}", shown(&out));
    assert!(
        !target.exists(),
        "uw tried never invents the file it appends to"
    );
    assert_eq!(
        std::fs::read_to_string(dir.join("docs/CHECKUP.md")).unwrap(),
        "# trials\n"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn usage_without_arguments_writes_nothing() {
    let dir = temp_repo("usage", b"# trials\n");
    let out = tried(&dir, &[]);
    assert!(!out.status.success(), "{}", shown(&out));
    assert!(shown(&out).contains("usage: uw tried"), "{}", shown(&out));
    assert_eq!(
        std::fs::read_to_string(dir.join("docs/CHECKUP.md")).unwrap(),
        "# trials\n"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

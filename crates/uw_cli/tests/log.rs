//! `uw log` against a made-up `rgl_log.txt` of `examples/log_probe` (ROADMAP A1.3): the real binary, the
//! probe's real source and the source map its build wrote (`tests/fixtures/log_probe_sourcemap.json`).

use std::process::Command;

const DIR: &str = env!("CARGO_MANIFEST_DIR");

#[test]
fn the_probe_log_points_at_the_probe_lines() {
    let fixtures = format!("{DIR}/tests/fixtures");
    let out = Command::new(env!("CARGO_BIN_EXE_uw"))
        .args(["log", &format!("{DIR}/../../examples/log_probe")])
        .args(["--file", &format!("{fixtures}/rgl_log_sample.txt")])
        .args(["--map", &format!("{fixtures}/log_probe_sourcemap.json")])
        .output()
        .expect("uw runs");
    let stdout = String::from_utf8(out.stdout).unwrap().replace("\r\n", "\n");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let expected = std::fs::read_to_string(format!("{fixtures}/rgl_log_expected.txt")).unwrap().replace("\r\n", "\n");
    assert_eq!(stdout, expected, "uw log output changed:\n{stdout}");
}

#[test]
fn without_a_source_map_it_asks_for_a_build() {
    let out = Command::new(env!("CARGO_BIN_EXE_uw"))
        .args(["log", &format!("{DIR}/tests/fixtures"), "--map", "no/such/sourcemap.json", "--file", "x"])
        .output()
        .expect("uw runs");
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("build the mod once with `uw build` first"));
}

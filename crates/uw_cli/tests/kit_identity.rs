//! Kit identity net (ROADMAP B0.2): the full `uw build` of each example project (overlay, the kit run
//! in staging, the three `.lock` files) gives the same bytes as the recorded digest in
//! `tests/kit_identity/<project>.txt`. Splitting or rewriting the compiler (B0.3+) must keep it green.
//!
//! Each project is copied to `target/tmp/kit-identity/` first, so the build never writes into
//! `examples/` (it writes `slots.lock`, `variables.lock`, `quick_strings.lock` back to the project) and
//! never into the kit (the kit runs in its own staging copy, `UW_HOME` points into the same temp folder).
//!
//! The test needs the real kit (`Module_system 1.171/`), the atlas (`target/uw-staging/atlas.json`) and
//! Python 2.7, found in the checkout or one of its parent folders (a worktree sits inside the main
//! checkout), or through `UW_KIT_DIR`, `UW_ATLAS` and `UW_PYTHON`. Without them it says so and passes.
//!
//! After a deliberate change to the generated files: `UW_BLESS=1 cargo test -p uw_cli --test kit_identity`
//! rewrites the digests; read the diff it wrote.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const MANIFEST: &str = env!("CARGO_MANIFEST_DIR");
const DIGESTS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/kit_identity");
const PROJECTS: [&str; 5] = ["alex", "praven_start", "steve", "sahibindenemesi", "menu_demo"];
const LOCKS: [&str; 3] = ["slots.lock", "variables.lock", "quick_strings.lock"];

fn bless() -> bool {
    std::env::var_os("UW_BLESS").is_some_and(|v| !v.is_empty() && v != "0")
}

fn repo() -> PathBuf {
    let root = Path::new(MANIFEST).join("..").join("..").canonicalize().expect("the repository root");
    // Windows' `\\?\C:\…` form confuses the kit's Python: keep the plain path.
    match root.to_str().and_then(|s| s.strip_prefix(r"\\?\")) {
        Some(plain) => PathBuf::from(plain),
        None => root,
    }
}

/// `rel` under the repository root or one of its parent folders.
fn find_up(rel: &str) -> Option<PathBuf> {
    repo().ancestors().map(|dir| dir.join(rel)).find(|path| path.exists())
}

fn from_env(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

struct Tools {
    kit: PathBuf,
    atlas: PathBuf,
    python: PathBuf,
}

fn tools() -> Result<Tools, String> {
    let kit = from_env("UW_KIT_DIR").or_else(|| find_up("Module_system 1.171")).filter(|p| p.is_dir());
    let atlas = from_env("UW_ATLAS").or_else(|| find_up("target/uw-staging/atlas.json")).filter(|p| p.is_file());
    let python = from_env("UW_PYTHON").or_else(|| Some(PathBuf::from(r"C:\Python27\python.exe"))).filter(|p| p.is_file());
    match (kit, atlas, python) {
        (Some(kit), Some(atlas), Some(python)) => Ok(Tools { kit, atlas, python }),
        (kit, atlas, python) => Err(format!(
            "missing:{}{}{}",
            if kit.is_none() { " kit (Module_system 1.171 / UW_KIT_DIR)" } else { "" },
            if atlas.is_none() { " atlas (target/uw-staging/atlas.json / UW_ATLAS)" } else { "" },
            if python.is_none() { " Python 2.7 (UW_PYTHON)" } else { "" },
        )),
    }
}

/// FNV-1a 64 of the text with `\r` removed (a CRLF checkout must not change the digest).
fn fnv(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes.iter().filter(|&&b| b != b'\r') {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap_or_else(|e| panic!("{}: {e}", to.display()));
    for entry in fs::read_dir(from).unwrap_or_else(|e| panic!("{}: {e}", from.display())).flatten() {
        let path = entry.path();
        let dest = to.join(entry.file_name());
        if path.is_dir() {
            copy_dir(&path, &dest);
        } else {
            fs::copy(&path, &dest).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        }
    }
}

/// Sorted `(name, path)` of the files directly in `dir` that `keep` accepts.
fn files(dir: &Path, keep: impl Fn(&str) -> bool) -> Vec<(String, PathBuf)> {
    let mut out: Vec<(String, PathBuf)> = fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .flatten()
        .filter(|entry| entry.path().is_file())
        .map(|entry| (entry.file_name().to_string_lossy().into_owned(), entry.path()))
        .filter(|(name, _)| keep(name))
        .collect();
    out.sort();
    out
}

fn line(out: &mut String, group: &str, name: &str, path: &Path) {
    let bytes = fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let _ = writeln!(out, "{group}/{name} {:016x}", fnv(&bytes));
}

/// Builds a copy of `examples/<project>` and returns its digest text, or the build's output on failure.
fn digest(project: &str, tools: &Tools) -> Result<String, String> {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("kit-identity").join(project);
    if root.exists() {
        fs::remove_dir_all(&root).unwrap_or_else(|e| panic!("{}: {e}", root.display()));
    }
    let copy = root.join(project);
    copy_dir(&repo().join("examples").join(project), &copy);
    let home = root.join("home");
    let output = Command::new(env!("CARGO_BIN_EXE_uw"))
        .arg("build")
        .arg(&copy)
        .arg("--no-install")
        .arg("--kit")
        .arg(&tools.kit)
        .arg("--atlas")
        .arg(&tools.atlas)
        .arg("--python")
        .arg(&tools.python)
        .current_dir(repo())
        .env("UW_HOME", &home)
        .env("UW_NO_AUTO_SETUP", "1")
        .output()
        .expect("run uw build");
    if !output.status.success() {
        // A project that does not build today (steve: a pre-existing check error) keeps its error text as
        // its identity, so a change in what it reports shows up too.
        let stderr = String::from_utf8_lossy(&output.stderr).replace("\r\n", "\n");
        let stderr = stderr
            .replace(copy.to_string_lossy().as_ref(), "<project>")
            .replace(home.to_string_lossy().as_ref(), "<home>");
        return Ok(format!("# Kit identity of examples/{project} (ROADMAP B0.2): `uw build` fails today with:\n{stderr}"));
    }
    let builds = home.join("build");
    let work: Vec<PathBuf> = fs::read_dir(&builds)
        .unwrap_or_else(|e| panic!("{}: {e}", builds.display()))
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    let [work] = work.as_slice() else { return Err(format!("{project}: expected one build folder in {}: {work:?}", builds.display())) };

    let mut out = format!(
        "# Kit identity of examples/{project} (ROADMAP B0.2): FNV-1a 64 of every file `uw build` makes.\n\
         # Rewrite only after a deliberate change: UW_BLESS=1 cargo test -p uw_cli --test kit_identity\n"
    );
    // The overlay uw writes (`native_*.py` are the kit's own modules, copied as they are).
    for (name, path) in files(&work.join("overlay"), |name| !name.starts_with("native_")) {
        line(&mut out, "overlay", &name, &path);
    }
    for (name, path) in files(&work.join("staging").join("out"), |_| true) {
        line(&mut out, "out", &name, &path);
    }
    for name in LOCKS {
        let path = copy.join(name);
        if path.is_file() {
            line(&mut out, "lock", name, &path);
        } else {
            let _ = writeln!(out, "lock/{name} (none)");
        }
    }
    Ok(out)
}

fn diff(expected: &str, actual: &str) -> String {
    let e: Vec<&str> = expected.lines().collect();
    let a: Vec<&str> = actual.lines().collect();
    let mut out = String::new();
    for x in e.iter().filter(|x| !a.contains(x)) {
        let _ = writeln!(out, "    - {x}");
    }
    for y in a.iter().filter(|y| !e.contains(y)) {
        let _ = writeln!(out, "    + {y}");
    }
    out
}

#[test]
fn kit_builds_of_the_examples_keep_their_identity() {
    let tools = match tools() {
        Ok(tools) => tools,
        Err(missing) => {
            eprintln!("kit identity skipped: {missing}");
            return;
        }
    };
    let projects: Vec<&str> = PROJECTS.iter().copied().filter(|p| repo().join("examples").join(p).is_dir()).collect();
    assert!(!projects.is_empty(), "none of {PROJECTS:?} is in examples/");
    // Each build has its own copy and UW_HOME, so they run side by side (~30 s each).
    let results: Vec<(&str, Result<String, String>)> = std::thread::scope(|scope| {
        let handles: Vec<_> = projects.iter().map(|&p| (p, scope.spawn(|| digest(p, &tools)))).collect();
        handles.into_iter().map(|(p, h)| (p, h.join().expect("the build thread"))).collect()
    });
    let mut failures = Vec::new();
    for (project, result) in results {
        let actual = match result {
            Ok(text) => text,
            Err(message) => {
                failures.push(message);
                continue;
            }
        };
        let path = Path::new(DIGESTS).join(format!("{project}.txt"));
        if bless() {
            fs::create_dir_all(DIGESTS).expect("tests/kit_identity");
            fs::write(&path, &actual).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            continue;
        }
        match fs::read_to_string(&path) {
            Ok(expected) if expected.replace("\r\n", "\n") == actual => {}
            Ok(expected) => failures.push(format!("{project}: the kit build changed:\n{}", diff(&expected.replace("\r\n", "\n"), &actual))),
            Err(_) => failures.push(format!("{project}: no digest at {} (run with UW_BLESS=1)", path.display())),
        }
    }
    assert!(
        failures.is_empty(),
        "kit identity broke (after a deliberate change: UW_BLESS=1 cargo test -p uw_cli --test kit_identity, then read the diff):\n\n{}",
        failures.join("\n\n")
    );
}

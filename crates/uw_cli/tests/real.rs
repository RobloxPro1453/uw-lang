//! Numbers with a fraction, played with `uw play`. Runs where the game's atlas is.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

struct Mod {
    root: PathBuf,
    atlas: PathBuf,
}

impl Drop for Mod {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

impl Mod {
    fn new(name: &str) -> Option<Mod> {
        let atlas = std::env::var_os("UW_ATLAS").map(PathBuf::from).unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/uw-staging/atlas.json"));
        if !atlas.is_file() {
            eprintln!("skipped: no atlas at {}", atlas.display());
            return None;
        }
        let root = std::env::temp_dir().join(format!("uw-real-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("folder");
        let made = Mod { root, atlas: std::fs::canonicalize(atlas).expect("atlas") };
        let (ok, text) = made.uw(&["new", "modum"], "");
        assert!(ok, "{text}");
        Some(made)
    }

    fn uw(&self, args: &[&str], typed: &str) -> (bool, String) {
        let mut run = Command::new(env!("CARGO_BIN_EXE_uw")).args(args).env("UW_ATLAS", &self.atlas).current_dir(&self.root).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().expect("uw runs");
        run.stdin.take().expect("piped").write_all(typed.as_bytes()).expect("typed");
        let out = run.wait_with_output().expect("uw ends");
        (out.status.success(), format!("{}\n{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
    }

    fn write(&self, text: &str) {
        std::fs::write(self.root.join("modum/mine.uw"), text).expect("write");
    }

    /// Runs the lines as a procedure; each of `shown` has to be said.
    fn shows(&self, outside: &str, lines: &str, shown: &[&str]) {
        self.write(&format!("{outside}\nprocedure Try;\nvar\n  x, y: real;\n  n: integer;\nbegin\n  x := 0;\n  y := 0;\n  n := 0;\n{lines}\n  message('left {{x}} {{y}} {{n}}');\nend;\n"));
        let expects: String = shown.iter().map(|text| format!("expect text \"{text}\"\n")).collect();
        let (ok, text) = self.uw(&["play", "modum"], &format!("run Try\n{expects}"));
        assert!(ok, "{lines}\n{text}");
    }

    /// What is wrong with the lines.
    fn refused(&self, lines: &str, word: &str) {
        self.write(&format!("procedure Try;\nvar\n  x: real;\n  n: integer;\nbegin\n  x := 1.5;\n  n := 1;\n  {lines}\n  message('{{x}} {{n}}');\nend;\n"));
        let (ok, text) = self.uw(&["check", "modum"], "");
        assert!(!ok && text.contains("line 8: ") && text.contains(word), "{lines}\n{text}");
    }
}

#[test]
fn a_fraction_is_counted_shown_kept_and_given_on() {
    let Some(here) = Mod::new("counts") else { return };
    // a half is a half
    here.shows("", "  x := 1.5;\n  message('A {x * 3} {7 / 2} {7 div 2} {x} {x + 1} {10 - x}');\n  y := 2 / 3;\n  message('B {y} {1 / 8} {1.05 * 1} {3 * 2.0} {n / 2}');", &["A 4.5 3.5 3 1.5 2.5 8.5", "B 0.666 0.125 1.05 6 0"]);
    // below zero
    here.shows("", "  x := -0.5;\n  message('A {x} {x * 3} {-1.25 * 1} {x + 0.5} {abs(x)}');\n  message('B {round(-1.6)} {round(-1.4)} {round(1.5)} {round(2.4)} {trunc(-1.6)} {trunc(1.6)} {round(n)}');", &["A -0.5 -1.5 -1.25 0 0.5", "B -2 -1 2 2 -1 1 0"]);
    // roots and sines, by the game's own operations
    here.shows("", "  x := sqrt(9.0) + sin(30);\n  y := sqrt(2);\n  n := round(100 * sqrt(n + 4));", &["left 3.5 1.414 200"]);
    // what is compared, and what a loop adds to
    here.shows(
        "",
        "  for i := 1 to 3 do x += 0.1;\n  if (x > 0.2) and (x < 1) then message('A yes');\n  if x = 0.3 then message('B yes');\n  if x in [0.3, 4] then message('C yes');\n  if n < 0.5 then message('D yes');\n  z := 1.25;\n  z *= 2;\n  message('E {z} {max(z, 1)}');\n  x /= 4;",
        &["A yes", "B yes", "C yes", "D yes", "E 2.5 2.5", "left 0.075 0 0"],
    );
    // the whole mod's, a thing's, a constant, what a procedure takes and what a function answers
    here.shows(
        "const Speed = 1.5;\nvar\n  rate: real;\n  bank: integer := 3;\n\nrecord Town;\n  tax: real;\n  shares: array[1..3] of real;\nend;\n\nfunction Half(much: real): real;\nbegin\n  return much / 2;\nend;\n\nfunction Near(much: real): integer;\nbegin\n  result := round(much);\nend;\n",
        "  message('A {rate} {Praven.tax}');\n  rate := 0.25;\n  rate += 1;\n  Praven.tax := 12;\n  Praven.tax -= 0.05;\n  Praven.shares[2] := rate * Speed;\n  message('B {rate} {Praven.tax} {Praven.shares[2]} {bank * Speed} {bank / 2}');\n  message('C {Half(5)} {Half(Praven.tax)} {Near(3.7)}');\n  if Praven.tax > 11.9 then message('D yes');\n  if rate = 1.25 then message('E yes');\n  n := round(bank * Speed);\n  y := Half(Half(3));",
        &["A 0 0", "B 1.25 11.95 1.875 4.5 1.5", "C 2.5 5.975 4", "D yes", "E yes", "left 0 0.75 5"],
    );
    // a place on the map, which the game counts in parts
    here.shows(
        "",
        "  var spot: Position := MainParty.position;\n  spot.x := 2.5;\n  spot.x += 1;\n  message('A {spot.x}');\n  spot.x := 3;\n  inc(spot.x);\n  spot.x -= 0.5;\n  message('B {spot.x}');",
        &["A 3.5", "B 3.5"],
    );
    // what the modder lets the game count in holds on every way through a question
    for (far, said) in [(100, "near 200"), (400, "far 0")] {
        here.shows(
            "",
            &format!("  var spot: Position := MainParty.position;\n  set_fixed_point_multiplier(100);\n  spot.x := {far};\n  if (spot.x > 2.5) and (n < 1) then message('far {{n}}')\n  else begin spot.y := 200; n := spot.y; message('near {{n}}'); end;\n  spot.y := 300;\n  set_fixed_point_multiplier(100);\n  n := spot.y;"),
            &[said, "left 0 0 300"],
        );
    }
    // said on one way only, or by a value: the game is asked
    for said in ["  set_fixed_point_multiplier(100);\n  if n > 5 then set_fixed_point_multiplier(10);", "  n := 100;\n  set_fixed_point_multiplier(n);", "  for i := 1 to 2 do begin spot.y := 2.5; set_fixed_point_multiplier(100); end;"] {
        here.shows("", &format!("  var spot: Position := MainParty.position;\n{said}\n  spot.x := 2.5;\n  spot.y := 200;\n  n := spot.x;\n  set_fixed_point_multiplier(1000);\n  message('A {{n}} {{spot.x}} {{spot.y}}');"), &["A 250 2500 2000"]);
    }
    // worked out with a root, it is still what the modder says; a text that only speaks of it says nothing
    here.shows("", "  var spot: Position := MainParty.position;\n  set_fixed_point_multiplier(round(sqrt(9)));\n  spot.x := 6;\n  set_fixed_point_multiplier(1000);\n  message('A {spot.x}');", &["A 2000"]);
    here.shows("", "  var spot: Position := MainParty.position;\n  if n > 5 then message('set_fixed_point_multiplier');\n  spot.x := 2.5;\n  spot.y := 3;\n  message('A {spot.x} {spot.y}');", &["A 2.5 3"]);
    // a constant that is another one, and what a loop goes over
    here.shows("const Speed = 1.5;\nconst Same = Speed;", "  message('A {Same} {Same * 2}');\n  for r in [Same, 2] do if r > 1.6 then message('B {r}') else message('C {r}');", &["A 1.5 3", "B 2", "C 1.5"]);
    here.shows("", "  set_fixed_point_multiplier(100);\n  for r in [sqrt(9), 1.5] do begin message('A {r}'); set_fixed_point_multiplier(10); end;\n  for i := 1 to round(sqrt(4)) do message('B {i}');", &["A 3", "A 1.5", "B 1", "B 2"]);
    // a text is no name of a constant
    here.shows("const speedLimit = 1.5;\nconst about = 'speedLimit';", "  n := about;\n  message('A {about} {n}');", &["A speedLimit speedLimit"]);
    // what a value comes back to is settled before the call
    here.shows(
        "var kept: array[1..3] of real;\n\nprocedure Fill(var at: integer; var value: real);\nbegin\n  at := 2;\n  value := 2.5;\nend;\n",
        "  n := 1;\n  Fill(n, kept[n]);\n  message('A {kept[1]} {kept[2]}');",
        &["A 2.5 0", "left 0 0 2"],
    );
    // the deeper a list stands, the more there is to read, and no more than that
    let deep = (0..40).fold("1.5".to_owned(), |inside, n| format!("max({n}, {inside})"));
    here.shows("", &format!("  x := {deep};\n  message('A {{round(-1000000000.6)}} {{round(1000000000.6)}}');"), &["A -1000000001 1000000001", "left 39 0 0"]);
    // large ones
    here.shows("", "  x := 1000000 * 1.5;\n  y := x * x / x;", &["left 1500000 1500000 0"]);
}

#[test]
fn a_fraction_goes_nowhere_that_counts_whole_ones() {
    let Some(here) = Mod::new("whole") else { return };
    for (told, word) in [
        ("const Cap = 1.5;\nvar all: array[0..Cap] of integer;", "line 2: `Cap` is no whole number a list can begin or end with"),
        ("const Cap = 1.5;\nconst Two = Cap * 2;", "line 2: `Cap` has a fraction, and a constant is not worked out with one"),
    ] {
        here.write(told);
        let (ok, text) = here.uw(&["check", "modum"], "");
        assert!(!ok && text.contains(word), "{told}\n{text}");
    }
    for (lines, word) in [
        ("Player.gold := 1.5;", "`gold` is a whole number; write `round(1.5)`"),
        ("n := x;", "`n` is a whole number; write `round(x)`"),
        ("n := 7 / 2;", "`n` is a whole number, and `/` gives a fraction: divide with `div`"),
        ("x := x div 2;", "`div` divides whole numbers"),
        ("Player.addGold(1.5);", "is a whole number; write `round(1.5)`"),
        ("n := (n + 2) * x;", "`n` is a whole number; write `round((n + 2) * x)`"),
        ("n += 0.5;", "`n` is a whole number"),
        ("spot := game.playerAgentNo.position; spot.x := 2.5; n := spot.y;", "`n` is a whole number; write `round("),
        ("if x in 1..5 then n := 2;", "`>=` and `<=`"),
        ("for x := 1 to 3 do n += 1;", "a loop counts whole ones: tell it `x: integer`"),
    ] {
        here.refused(lines, word);
    }
}

/// The operations that count in `set_fixed_point_multiplier` get thousandths, and are left as they were.
#[test]
fn the_game_is_told_what_a_fraction_is_counted_in() {
    let Some(here) = Mod::new("parts") else { return };
    // 2124 set_fixed_point_multiplier, 729 position_set_x, 730 y, 731 z; the place is 43
    for (lines, wanted) in [
        ("  set_fixed_point_multiplier(100);\n  spot.y := 0.25;\n  spot.z := 7;", "2124 1 100 2124 1 1000 730 2 43 250 2124 1 100 731 2 43 7"),
        // no fraction, no change
        ("  spot.z := 7;", "731 2 43 7"),
    ] {
        here.write(&format!("procedure Try;\nbegin\n  spot := game.playerAgentNo.position;\n{lines}\nend;\n"));
        let (ok, text) = here.uw(&["build", "modum", "--no-install"], "");
        assert!(ok, "{text}");
        let built = std::fs::read_to_string(here.root.join("target/uw-build/modum/staging/out/scripts.txt")).expect("built").replace('\r', "");
        let code = built.split("\ntry -1\n").nth(1).expect("the procedure is there").lines().next().unwrap_or_default().trim_end().to_owned();
        assert!(code.ends_with(&format!(" {wanted}")) && !code.trim_end_matches(wanted).contains("2124"), "{lines}\n{code}");
    }
    // nobody says what is counted in what: three is three, beside two and a half; who runs this one counts as before
    here.shows(
        "procedure Place;\nvar spot: Position;\nbegin\n  spot := MainParty.position;\n  spot.z := 7;\n  spot.x := 2.5;\n  spot.y := 3;\n  message('A {spot.x} {spot.y} {spot.z}');\nend;\n",
        "  var there: Position := MainParty.position;\n  set_fixed_point_multiplier(100);\n  there.x := 250;\n  Place;\n  n := there.x;",
        &["A 2.5 3 7", "left 0 0 250"],
    );
}

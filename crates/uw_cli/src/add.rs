//! `uw add`: puts a piece somebody wrote in UW (a folder of `.uw` files) into this mod.
//!
//! A piece is copied, so the mod holds everything it is made of, can be read and changed whole, and builds without
//! a network. `.piece` beside the copy keeps where it came from and what each file was, so adding it again
//! brings the new version and never writes over a line the modder changed.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const USAGE: &str = "usage: uw add [<piece> | <folder> | <git address>[#<folder in it>]] [--to <folder>] [--mod <folder>]
  without a name: the pieces that come with UW
  --to <folder>   where it goes in the mod (pieces/<name>)
  --mod <folder>  the mod (this folder)";

/// The file that remembers a copy.
const NOTE: &str = ".piece";
/// What a piece is made of; anything else in its folder stays there.
const KINDS: [&str; 14] = ["uw", "play", "md", "txt", "png", "jpg", "dds", "brf", "sco", "wav", "ogg", "mp3", "toml", "csv"];
const MOST_FILES: usize = 400;

/// The pieces that come with UW: name, what it is, its files.
type Piece = (&'static str, &'static [(&'static str, &'static str)]);
const OURS: [Piece; 16] = [
    ("bank", &[("bank.uw", include_str!("../../../pieces/bank/bank.uw")), ("bank.play", include_str!("../../../pieces/bank/bank.play"))]),
    ("caravan", &[("caravan.uw", include_str!("../../../pieces/caravan/caravan.uw")), ("caravan.play", include_str!("../../../pieces/caravan/caravan.play"))]),
    ("challenge", &[("challenge.uw", include_str!("../../../pieces/challenge/challenge.uw")), ("challenge.play", include_str!("../../../pieces/challenge/challenge.play"))]),
    ("companion", &[("companion.uw", include_str!("../../../pieces/companion/companion.uw")), ("companion.play", include_str!("../../../pieces/companion/companion.play"))]),
    ("courier", &[("courier.uw", include_str!("../../../pieces/courier/courier.uw")), ("courier.play", include_str!("../../../pieces/courier/courier.play"))]),
    ("ferry", &[("ferry.uw", include_str!("../../../pieces/ferry/ferry.uw")), ("ferry.play", include_str!("../../../pieces/ferry/ferry.play"))]),
    ("guildjob", &[("guildjob.uw", include_str!("../../../pieces/guildjob/guildjob.uw")), ("guildjob.play", include_str!("../../../pieces/guildjob/guildjob.play"))]),
    ("hunt", &[("hunt.uw", include_str!("../../../pieces/hunt/hunt.uw")), ("hunt.play", include_str!("../../../pieces/hunt/hunt.play"))]),
    ("inn", &[("inn.uw", include_str!("../../../pieces/inn/inn.uw")), ("inn.play", include_str!("../../../pieces/inn/inn.play"))]),
    ("investor", &[("investor.uw", include_str!("../../../pieces/investor/investor.uw")), ("investor.play", include_str!("../../../pieces/investor/investor.play"))]),
    ("ledger", &[("ledger.uw", include_str!("../../../pieces/ledger/ledger.uw")), ("ledger.play", include_str!("../../../pieces/ledger/ledger.play"))]),
    ("smith", &[("smith.uw", include_str!("../../../pieces/smith/smith.uw")), ("smith.play", include_str!("../../../pieces/smith/smith.play"))]),
    ("workshop", &[("workshop.uw", include_str!("../../../pieces/workshop/workshop.uw")), ("workshop.play", include_str!("../../../pieces/workshop/workshop.play"))]),
    ("rumours", &[("rumours.uw", include_str!("../../../pieces/rumours/rumours.uw")), ("rumours.play", include_str!("../../../pieces/rumours/rumours.play"))]),
    ("spy", &[("spy.uw", include_str!("../../../pieces/spy/spy.uw")), ("spy.play", include_str!("../../../pieces/spy/spy.play"))]),
    ("trainer", &[("trainer.uw", include_str!("../../../pieces/trainer/trainer.uw")), ("trainer.play", include_str!("../../../pieces/trainer/trainer.play"))]),
];

type Files = BTreeMap<String, Vec<u8>>;

fn sum(bytes: &[u8]) -> String {
    // FNV-1a: the same in every version of UW. A file git or an editor gave other line ends is the same file
    let sum = bytes.iter().filter(|byte| **byte != b'\r').fold(0xcbf2_9ce4_8422_2325_u64, |sum, byte| (sum ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3));
    format!("{sum:016x}")
}

/// The first note of a piece's text: what it is.
fn about(files: &Files) -> String {
    let texts = files.iter().filter(|(name, _)| name.ends_with(".uw"));
    texts.filter_map(|(_, bytes)| std::str::from_utf8(bytes).ok()?.lines().next()?.strip_prefix("//").map(|line| line.trim().to_owned())).next().unwrap_or_default()
}

/// The pieces for `uw words`: name, what it is, and its text.
pub fn texts() -> impl Iterator<Item = (&'static str, String, &'static str)> {
    OURS.iter().flat_map(|(name, files)| {
        let about = ours(name).map(|files| about(&files)).unwrap_or_default();
        files.iter().filter(|(file, _)| file.ends_with(".uw")).map(move |(_, text)| (*name, about.clone(), *text))
    })
}

fn ours(name: &str) -> Option<Files> {
    let (_, files) = OURS.iter().find(|(own, _)| *own == name)?;
    Some(files.iter().map(|(name, text)| ((*name).to_owned(), text.as_bytes().to_vec())).collect())
}

fn read_folder(root: &Path, folder: &Path, into: &mut Files) -> Result<(), String> {
    let said = |e: std::io::Error| format!("{}: {e}", folder.display());
    for entry in std::fs::read_dir(folder).map_err(said)? {
        let entry = entry.map_err(said)?;
        let (path, kind) = (entry.path(), entry.file_type().map_err(said)?);
        let name = entry.file_name().to_string_lossy().into_owned();
        // a link could lead out of the piece
        if kind.is_symlink() || name.starts_with('.') || name == "target" {
            continue;
        }
        if kind.is_dir() {
            read_folder(root, &path, into)?;
            continue;
        }
        let known = path.extension().is_some_and(|ending| KINDS.iter().any(|kind| ending.eq_ignore_ascii_case(kind)));
        if (known && name != "uw.toml" && name != "names.uw") || name.to_uppercase().starts_with("LICENSE") {
            let inside = path.strip_prefix(root).unwrap_or(&path).to_string_lossy().replace('\\', "/");
            into.insert(inside, std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?);
        }
        if into.len() > MOST_FILES {
            return Err(format!("{} holds more than {MOST_FILES} files: that is a whole mod; name the folder of the piece in it", root.display()));
        }
    }
    Ok(())
}

fn from_folder(folder: &Path) -> Result<Files, String> {
    if folder.join("order.lock").is_file() {
        return Err(format!("{} is a whole mod; name the folder of the piece in it", folder.display()));
    }
    let mut files = Files::new();
    read_folder(folder, folder, &mut files)?;
    if !files.keys().any(|name| name.ends_with(".uw")) {
        return Err(format!("there is no .uw file in {}", folder.display()));
    }
    Ok(files)
}

/// Where it came from, as the mod may show the world: no folder of this computer, no password in an address.
fn told(from: &str) -> String {
    if !is_address(from) || from.starts_with("file://") {
        let last = from.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or_default();
        return last.to_owned();
    }
    match from.split_once("://") {
        Some((kind, rest)) => {
            let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
            format!("{kind}://{}/{path}", host.rsplit('@').next().unwrap_or(host))
        }
        None => from.to_owned(),
    }
}

fn is_address(from: &str) -> bool {
    ["https://", "http://", "ssh://", "git@", "file://"].iter().any(|start| from.starts_with(start))
}

fn from_git(from: &str) -> Result<Files, String> {
    let (address, inside) = from.split_once('#').unwrap_or((from, ""));
    if Path::new(inside).components().any(|part| !matches!(part, std::path::Component::Normal(_))) {
        return Err(format!("`{inside}` is not a folder in it"));
    }
    let there = std::env::temp_dir().join(format!("uw-add-{}", std::process::id()));
    let out = Command::new("git").args(["clone", "--quiet", "--depth", "1", "--", address]).arg(&there).output();
    let out = out.map_err(|e| format!("git is needed to fetch {address}: {e}"))?;
    let files = if out.status.success() {
        from_folder(&there.join(inside))
    } else {
        Err(format!("could not fetch {address}: {}", String::from_utf8_lossy(&out.stderr).trim()))
    };
    // our own copy in the temporary folder; what stays of it harms nobody
    let _ = std::fs::remove_dir_all(&there);
    files
}

/// `troop`, `RedGuard` of `troop RedGuard like X;`: the things a text makes, none that it only extends.
fn makes(text: &str) -> impl Iterator<Item = (&str, &str)> {
    text.lines().filter(|line| line.starts_with(|c: char| c.is_ascii_alphabetic())).filter_map(|line| {
        let mut words = line.split(|c: char| !c.is_alphanumeric() && c != '_').filter(|word| !word.is_empty());
        let (kind, name) = (words.next()?, words.next()?);
        (!matches!(kind, "extend" | "override" | "remove" | "every" | "on" | "begin" | "end" | "record" | "talk")).then_some((kind, name))
    })
}

/// What an earlier copy was: file -> sum.
fn remembered(note: &Path) -> BTreeMap<String, String> {
    let text = std::fs::read_to_string(note).unwrap_or_default();
    text.lines().filter_map(|line| line.strip_prefix("file ")?.split_once(' ')).map(|(sum, name)| (name.to_owned(), sum.to_owned())).collect()
}

/// Copies the piece. Nothing is written unless everything can be.
fn put(files: &Files, from: &str, root: &Path, to: &Path) -> Result<(), String> {
    let old = remembered(&to.join(NOTE));
    let mut changed = Vec::new();
    for name in files.keys().chain(old.keys()) {
        let Ok(there) = std::fs::read(to.join(name)) else { continue };
        let there = sum(&there);
        if old.get(name) != Some(&there) && files.get(name).is_none_or(|new| sum(new) != there) {
            changed.push(name.as_str());
        }
    }
    changed.sort_unstable();
    changed.dedup();
    if !changed.is_empty() {
        return Err(format!("{} has your own changes in {}; nothing was written. Move that folder elsewhere, or give another one with --to", to.display(), changed.join(", ")));
    }
    let new = files.iter().filter(|(name, _)| name.ends_with(".uw")).filter_map(|(_, bytes)| std::str::from_utf8(bytes).ok());
    for (kind, name) in new.flat_map(makes) {
        if let Some(place) = crate::whereis::made(root, kind, name, to) {
            return Err(format!("this mod already has a {kind} called {name} ({place}); nothing was written"));
        }
    }
    let said = |path: &Path| { let path = path.display().to_string(); move |e: std::io::Error| format!("{path}: {e}") };
    for (name, bytes) in files {
        let path = to.join(name);
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder).map_err(said(folder))?;
        }
        std::fs::write(&path, bytes).map_err(said(&path))?;
    }
    // a file the new version has no more, and nobody changed
    for name in old.keys().filter(|name| !files.contains_key(*name)) {
        let _ = std::fs::remove_file(to.join(name));
    }
    let note = files.iter().fold(format!("from {}\n", told(from)), |note, (name, bytes)| note + &format!("file {} {name}\n", sum(bytes)));
    std::fs::write(to.join(NOTE), note).map_err(said(to))
}

fn list() {
    println!("Pieces that come with UW:");
    for (name, _) in OURS {
        println!("  {name:<10}{}", about(&ours(name).unwrap_or_default()));
    }
    println!("`uw add <name>` in your mod's folder copies one in; so does a folder, or the address of a git repository.");
}

pub fn cmd(args: &[String]) -> ExitCode {
    let (mut from, mut to, mut root) = (None, None, PathBuf::from("."));
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--help" | "-h" => {
                println!("{USAGE}");
                return ExitCode::SUCCESS;
            }
            "--to" | "--mod" => match args.next() {
                Some(folder) if arg == "--to" => to = Some(PathBuf::from(folder)),
                Some(folder) => root = PathBuf::from(folder),
                None => return crate::fail(&format!("{arg} needs a folder\n{USAGE}")),
            },
            other if other.starts_with('-') || from.is_some() => return crate::fail(&format!("I do not know `{other}`\n{USAGE}")),
            other => from = Some(other.to_owned()),
        }
    }
    let Some(from) = from else {
        list();
        return ExitCode::SUCCESS;
    };
    match add(&from, &root, to) {
        Ok(text) => {
            print!("{text}");
            ExitCode::SUCCESS
        }
        Err(message) => crate::fail(&message),
    }
}

fn add(from: &str, root: &Path, to: Option<PathBuf>) -> Result<String, String> {
    if !root.join("uw.toml").is_file() || !uw_decomp::project::source::is_pascal(root) {
        return Err(format!("there is no mod in {}: go into the folder of one made with `uw new`, or say where it is: --mod <folder>", std::path::absolute(root).unwrap_or_else(|_| root.to_owned()).display()));
    }
    let files = if is_address(from) {
        from_git(from)?
    } else if let Some(files) = ours(from) {
        files
    } else if Path::new(from).is_dir() {
        from_folder(Path::new(from))?
    } else {
        let names: Vec<&str> = OURS.iter().map(|(name, _)| *name).collect();
        return Err(format!("there is no piece and no folder called `{from}`; with UW come {}", names.join(", ")));
    };
    let last = from.trim_end_matches(['/', '\\']).rsplit(['/', '\\', '#']).next().unwrap_or(from).trim_end_matches(".git");
    let name: String = last.chars().filter(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | ' ')).collect();
    if name.is_empty() && to.is_none() {
        return Err(format!("say where it goes: --to <folder>\n{USAGE}"));
    }
    let inside = to.unwrap_or_else(|| Path::new("pieces").join(name));
    let place = root.join(&inside);
    put(&files, from, root, &place)?;
    let mut said = format!("Added {}: {}\n", place.display(), about(&files));
    for (name, bytes) in files.iter().filter(|(name, _)| name.ends_with(".uw")) {
        let made: Vec<String> = std::str::from_utf8(bytes).map(|text| makes(text).map(|(kind, name)| format!("{kind} {name}")).collect()).unwrap_or_default();
        said += &format!("  {name}: {}\n", made.join(", "));
    }
    if files.keys().any(|name| name.ends_with(".play")) {
        said += "It brings its own tests: `uw test` plays them.\n";
    }
    Ok(said)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a_mod(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("uw-add-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("uw.toml"), "native_text = 4\n").unwrap();
        dir
    }

    #[test]
    fn a_piece_comes_again_but_never_over_a_change() {
        let dir = a_mod("again");
        let piece = dir.join(".elsewhere").join("well");
        std::fs::create_dir_all(&piece).unwrap();
        std::fs::write(piece.join("well.uw"), "// A well.\nconst depth = 3;\n").unwrap();
        std::fs::write(piece.join("run.exe"), "no").unwrap();
        let from = piece.display().to_string();
        let said = add(&from, &dir, None).unwrap();
        assert!(said.contains("A well.") && said.contains("const depth"), "{said}");
        let mine = dir.join("pieces/well/well.uw");
        assert!(std::fs::read_to_string(dir.join("pieces/well/.piece")).unwrap().starts_with("from well\n"));
        assert_eq!(told("https://me:secret@example.invalid/a/b#inn"), "https://example.invalid/a/b#inn");
        assert!(mine.is_file() && !dir.join("pieces/well/run.exe").exists());
        // the new version takes the place of the old
        std::fs::write(piece.join("well.uw"), "// A well.\nconst depth = 4;\n").unwrap();
        add(&from, &dir, None).unwrap();
        assert!(std::fs::read_to_string(&mine).unwrap().contains('4'));
        // but not of a line the modder wrote
        std::fs::write(&mine, "// A well.\nconst depth = 99;\n").unwrap();
        let error = add(&from, &dir, None).unwrap_err();
        assert!(error.contains("your own changes in well.uw"), "{error}");
        assert!(std::fs::read_to_string(&mine).unwrap().contains("99"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_name_the_mod_has_stops_it_before_a_line_is_written() {
        let dir = a_mod("twice");
        std::fs::write(dir.join("mine.uw"), "menu BankCounter;\nbegin\nend;\n").unwrap();
        let error = add("bank", &dir, None).unwrap_err();
        assert!(error.contains("already has a menu called BankCounter (mine.uw:1)"), "{error}");
        assert!(!dir.join("pieces").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

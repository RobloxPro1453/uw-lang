//! UW Studio: egui viewer for UW outputs, with two top-level modes.
//!
//! Layering (dependencies point downward; `view` is the shell that wires them):
//! - `engine` — model and rules for a decompiled mod (`rawops.json`): blocks,
//!   records, cross-references. No window, no disk.
//! - `storage` — disk: loads a decompile folder (`<mod>/uw/`) into the engine
//!   model. No window code.
//! - `ui_decompile` — decompile-browser rendering over engine/storage state.
//!   No disk access, no rules of its own.
//! - `view` — the application shell: state, frame loop and mode dispatch
//!   (flow canvas in `view/canvas.rs`, panels/dialogs in `view/panels.rs`).
//!   Together with `data`/`layout`/`text` it serves the Flow mode.
//! - this file (`main`) — only the entry point: parses `Args`, sizes and
//!   titles the window, and hands `Args` on to `view::App::new`.
//!
//! Modes (`view::Mode`): `Flow` (default) draws an interactive canvas over a
//! flow JSON (`--open` or a positional path, plus `--root`/`--select`/
//! `--expand-all`); `Decompile` (`--folder <mod folder>`) browses `<mod>/uw/`
//! as tree | UW text | xref. Headless `--screenshot`/`--self-test` runs need
//! no folder picker: folder and file come from `Args` alone, so
//! `--folder … --screenshot …` works without any display interaction.

// no console window next to the app on Windows (release builds)
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod data;
mod engine;
mod layout;
mod storage;
mod text;
mod ui_decompile;
mod view;

use eframe::egui;

/// Command line: `--screenshot f.png`, `--self-test f.json`, `--root <id>`, `--select <id>`,
/// `--expand-all`, `--folder <mod folder>` (decompile browser), optional file path to open.
#[derive(Default, Clone)]
pub struct Args {
    pub screenshot: Option<String>,
    pub self_test: Option<String>,
    pub open: Option<String>,
    pub expand_all: bool,
    pub select: Option<String>,
    /// `--root <id>`: start the view from this node
    pub root: Option<String>,
    /// `--folder <path>`: open a decompiled mod folder (`<path>/uw/`) in the browser
    pub folder: Option<String>,
}

fn parse_args() -> Args {
    parse_from(std::env::args().skip(1))
}

/// Parses the arguments after the program name. Unknown `--…` tokens are
/// ignored, exactly as before this extraction.
fn parse_from<I: Iterator<Item = String>>(iter: I) -> Args {
    let mut a = Args::default();
    let mut it = iter;
    while let Some(x) = it.next() {
        match x.as_str() {
            "--screenshot" => a.screenshot = it.next(),
            "--self-test" => a.self_test = it.next(),
            "--expand-all" => a.expand_all = true,
            "--select" => a.select = it.next(),
            "--root" => a.root = it.next(),
            "--folder" => a.folder = it.next(),
            "--open" => a.open = it.next(),
            s if !s.starts_with("--") => a.open = Some(s.to_string()),
            _ => {}
        }
    }
    a
}

/// Window title: the decompile folder's name when `--folder` is given, else
/// the opened file's stem when `--open` (or a positional path) is given, else
/// plain `"UW Studio"`. When both are given the folder wins, matching the
/// view switching to Decompile mode in that case.
fn window_title(args: &Args) -> String {
    if let Some(folder) = args.folder.as_deref() {
        if let Some(name) = path_label(folder, false) {
            return format!("UW Studio — {name}");
        }
    }
    if let Some(open) = args.open.as_deref() {
        if let Some(stem) = path_label(open, true) {
            return format!("UW Studio — {stem}");
        }
    }
    "UW Studio".to_string()
}

/// The file name (or stem, when `stem_only`) of a path, for the window title.
/// Falls back to the file name, then to the path with trailing separators
/// trimmed, so odd inputs (`".."`, `"/"`, `""`) degrade gracefully.
fn path_label(path: &str, stem_only: bool) -> Option<String> {
    let p = std::path::Path::new(path);
    let picked = if stem_only { p.file_stem() } else { p.file_name() };
    if let Some(s) = picked.and_then(|x| x.to_str()) {
        if !s.trim().is_empty() {
            return Some(s.to_string());
        }
    }
    if let Some(s) = p.file_name().and_then(|x| x.to_str()) {
        if !s.trim().is_empty() {
            return Some(s.to_string());
        }
    }
    let trimmed = path.trim_end_matches(|c| c == '/' || c == '\\');
    (!trimmed.trim().is_empty()).then(|| trimmed.to_string())
}

fn main() -> eframe::Result<()> {
    let args = parse_args();
    let headless = args.screenshot.is_some() || args.self_test.is_some();
    let title = window_title(&args);
    let mut vb = egui::ViewportBuilder::default()
        .with_inner_size([1280.0, 800.0])
        .with_min_inner_size([720.0, 480.0])
        .with_title(title);
    if headless {
        vb = vb.with_active(false);
        #[cfg(windows)]
        {
            vb = vb.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }
    let options = eframe::NativeOptions {
        viewport: vb,
        ..Default::default()
    };
    eframe::run_native(
        "uw-studio",
        options,
        Box::new(move |cc| Ok(Box::new(view::App::new(cc, args.clone())))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(argv: &[&str]) -> Args {
        parse_from(argv.iter().map(|s| s.to_string()))
    }

    #[test]
    fn folder_flag() {
        let a = parse(&["--folder", "C:\\mods\\Native"]);
        assert_eq!(a.folder.as_deref(), Some("C:\\mods\\Native"));
        assert!(a.open.is_none());
    }

    #[test]
    fn select_flag() {
        let a = parse(&["--select", "scripts/game_start"]);
        assert_eq!(a.select.as_deref(), Some("scripts/game_start"));
    }

    #[test]
    fn positional_open() {
        let a = parse(&["graph.json"]);
        assert_eq!(a.open.as_deref(), Some("graph.json"));
        let b = parse(&["--open", "other.json"]);
        assert_eq!(b.open.as_deref(), Some("other.json"));
    }

    #[test]
    fn unknown_flags_ignored() {
        let a = parse(&["--bogus", "--also-bogus"]);
        assert!(a.open.is_none());
        assert!(a.folder.is_none());
        assert!(a.select.is_none());
        assert!(!a.expand_all);
        // an unknown flag does not swallow a following known flag
        let b = parse(&["--bogus", "--folder", "mymod"]);
        assert_eq!(b.folder.as_deref(), Some("mymod"));
        assert!(b.open.is_none());
    }

    #[test]
    fn screenshot_with_folder_parses_both() {
        // headless runs take the folder from Args alone (no picker)
        let a = parse(&["--folder", "mymod", "--screenshot", "shot.png"]);
        assert_eq!(a.folder.as_deref(), Some("mymod"));
        assert_eq!(a.screenshot.as_deref(), Some("shot.png"));
    }

    #[test]
    fn title_fallback_folder_and_open() {
        assert_eq!(window_title(&Args::default()), "UW Studio");
        let folder = Args {
            folder: Some("C:/mods/MyMod".into()),
            ..Default::default()
        };
        assert_eq!(window_title(&folder), "UW Studio — MyMod");
        let open = Args {
            open: Some("data/flows/main_menu.json".into()),
            ..Default::default()
        };
        assert_eq!(window_title(&open), "UW Studio — main_menu");
        // both given: the folder wins (Decompile mode), trailing slash ok
        let both = Args {
            folder: Some("mods/TradeMod/".into()),
            open: Some("x.json".into()),
            ..Default::default()
        };
        assert_eq!(window_title(&both), "UW Studio — TradeMod");
    }
}

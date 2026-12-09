//! The application state, loading, layout glue and the frame loop.
//! Drawing lives in `view/canvas.rs`, side panels and dialogs in `view/panels.rs`.

mod canvas;
mod panels;

use crate::data::{self, Flow};
use crate::layout::{self, Item};
use crate::text;
use crate::Args;
use eframe::egui::{
    self, Color32, Context, FontFamily, FontId, Key, Modifiers, Pos2, Rect, TextFormat, Vec2,
};
use egui::text::LayoutJob;
use std::collections::{HashMap, HashSet, VecDeque};

pub(crate) const CARD_W: f32 = 280.0;
pub(crate) const PAD: f32 = 12.0;
pub(crate) const ID_ROW: f32 = 20.0;
pub(crate) const OPT_H: f32 = 28.0;
pub(crate) const TITLE_PX: f32 = 15.0;
pub(crate) const LOD_ZOOM: f32 = 0.5;
pub(crate) const MIN_ZOOM: f32 = 0.10;
pub(crate) const MAX_ZOOM: f32 = 3.0;
pub(crate) const DEFAULT_LEVELS: usize = 3;
pub(crate) const EXPAND_ALL_WARN: usize = 150;

#[derive(Clone, Copy)]
pub(crate) struct Pal {
    pub bg: Color32,
    pub dot: Color32,
    pub card: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub edge: Color32,
    pub edge_back: Color32,
    pub shadow: Color32,
    pub good: Color32,
    pub bad: Color32,
    pub warn: Color32,
}

pub(crate) fn palette(dark: bool) -> Pal {
    if dark {
        Pal {
            bg: Color32::from_rgb(30, 30, 30),
            dot: Color32::from_rgb(38, 38, 38),
            card: Color32::from_rgb(40, 40, 42),
            border: Color32::from_rgb(66, 66, 75),
            text: Color32::from_rgb(222, 222, 226),
            muted: Color32::from_rgb(140, 140, 152),
            accent: Color32::from_rgb(139, 108, 239),
            edge: Color32::from_rgb(104, 112, 135),
            edge_back: Color32::from_rgb(176, 138, 92),
            shadow: Color32::from_black_alpha(110),
            good: Color32::from_rgb(88, 190, 120),
            bad: Color32::from_rgb(226, 90, 90),
            warn: Color32::from_rgb(238, 160, 70),
        }
    } else {
        Pal {
            bg: Color32::from_rgb(244, 244, 247),
            dot: Color32::from_rgb(214, 214, 222),
            card: Color32::from_rgb(255, 255, 255),
            border: Color32::from_rgb(214, 214, 224),
            text: Color32::from_rgb(36, 36, 42),
            muted: Color32::from_rgb(120, 120, 134),
            accent: Color32::from_rgb(112, 76, 220),
            edge: Color32::from_rgb(134, 142, 166),
            edge_back: Color32::from_rgb(190, 130, 60),
            shadow: Color32::from_black_alpha(46),
            good: Color32::from_rgb(40, 150, 80),
            bad: Color32::from_rgb(210, 60, 60),
            warn: Color32::from_rgb(220, 130, 30),
        }
    }
}

/// Letter and colour of a node kind. Unknown kinds get a generic "?" pill.
pub(crate) fn kind_style(kind: &str) -> (&'static str, Color32) {
    match kind {
        "menu" => ("M", Color32::from_rgb(139, 108, 239)),
        "script" => ("S", Color32::from_rgb(110, 150, 240)),
        "mission_template" => ("T", Color32::from_rgb(232, 150, 70)),
        "scene" => ("C", Color32::from_rgb(90, 180, 120)),
        "presentation" => ("P", Color32::from_rgb(220, 110, 160)),
        "screen" => ("E", Color32::from_rgb(80, 180, 200)),
        "dialog" => ("D", Color32::from_rgb(200, 180, 80)),
        "other" => ("o", Color32::from_rgb(150, 150, 160)),
        _ => ("?", Color32::from_rgb(150, 150, 160)),
    }
}

pub(crate) fn changed_color(c: &Option<String>, pal: &Pal) -> Option<Color32> {
    match c.as_deref() {
        Some("added") => Some(pal.good),
        Some("removed") => Some(pal.bad),
        Some("changed") => Some(pal.warn),
        _ => None,
    }
}

/// Size of a node in world units (measured once per node).
#[derive(Clone, Copy)]
pub(crate) struct Geo {
    pub pill: bool,
    pub w: f32,
    pub h: f32,
    pub title_h: f32,
    /// height of the one-or-two-line description under the id (0 = none)
    pub sum_h: f32,
}

impl Geo {
    pub fn rows_y0(&self) -> f32 {
        PAD + self.title_h + 6.0 + ID_ROW + self.sum_h + 8.0
    }
    pub fn lod_h(&self) -> f32 {
        self.title_h + 2.0 * PAD
    }
}

#[derive(PartialEq, Clone, Copy)]
pub(crate) enum SearchMode {
    Goto,
    SetRoot,
}

pub(crate) struct SearchState {
    pub query: String,
    pub sel: usize,
    pub mode: SearchMode,
}

/// Top-level mode: the flow canvas, or the decompile browser.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Mode {
    #[default]
    Flow,
    Decompile,
}

pub struct App {
    pub(crate) ctx: Context,
    pub(crate) args: Args,
    pub(crate) flow: Flow,
    pub(crate) source_label: String,
    pub(crate) root: usize,
    pub(crate) root_pref: usize,
    pub(crate) expanded: HashSet<usize>,
    pub(crate) depth: HashMap<usize, usize>,
    pub(crate) visible: Vec<usize>,
    pub(crate) target: HashMap<usize, (f32, f32)>,
    pub(crate) cur: HashMap<usize, (f32, f32)>,
    pub(crate) geo: HashMap<usize, Geo>,
    pub(crate) needs_layout: bool,
    pub(crate) pan: Vec2,
    pub(crate) zoom: f32,
    pub(crate) goal: Option<(Vec2, f32)>,
    pub(crate) wheel: Option<(Pos2, f32)>,
    pub(crate) canvas: Rect,
    pub(crate) first_fit: bool,
    pub(crate) selected: Option<usize>,
    pub(crate) flash: Option<(usize, f64)>,
    pub(crate) search: Option<SearchState>,
    pub(crate) toast: Option<(String, f64)>,
    pub(crate) error: Option<String>,
    pub(crate) confirm_all: bool,
    pub(crate) theme_pref: u8,
    pub(crate) frame: u64,
    pub(crate) shot_requested: bool,
    // bookkeeping for the self test
    pub(crate) hud_top: bool,
    pub(crate) hud_minimap: bool,
    pub(crate) hud_zoom: bool,
    pub(crate) cards_drawn: usize,
    pub(crate) pills_drawn: usize,
    pub(crate) self_test_done: bool,
    pub(crate) side_filter: String,
    pub(crate) mode: Mode,
    pub(crate) browser: crate::ui_decompile::DecompileBrowser,
}

fn settings_path() -> Option<std::path::PathBuf> {
    dirs::config_dir().map(|d| d.join("uw_studio").join("settings.txt"))
}

fn read_settings() -> (Option<String>, u8) {
    let mut last = None;
    let mut theme = 0;
    if let Some(p) = settings_path() {
        if let Ok(s) = std::fs::read_to_string(p) {
            for l in s.lines() {
                if let Some(v) = l.strip_prefix("last=") {
                    last = Some(v.to_string());
                } else if let Some(v) = l.strip_prefix("theme=") {
                    theme = v.trim().parse().unwrap_or(0);
                }
            }
        }
    }
    (last, theme)
}

/// Remembers the last opened file and the theme. Never touches the JSON files.
pub(crate) fn write_settings(last: Option<&str>, theme: u8) {
    if let Some(p) = settings_path() {
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let prev_last = read_settings().0;
        let last = last.map(|s| s.to_string()).or(prev_last);
        let mut s = String::new();
        if let Some(l) = last {
            s.push_str(&format!("last={l}\n"));
        }
        s.push_str(&format!("theme={theme}\n"));
        let _ = std::fs::write(p, s);
    }
}

fn install_fonts(ctx: &Context) {
    let mut fonts = egui::FontDefinitions::default();
    let mut add = |name: &str, path: &str, fam: FontFamily| {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert(name.to_string(), egui::FontData::from_owned(bytes));
            fonts.families.entry(fam).or_default().insert(0, name.to_string());
        }
    };
    add("segoe", "C:/Windows/Fonts/segoeui.ttf", FontFamily::Proportional);
    add("consolas", "C:/Windows/Fonts/consola.ttf", FontFamily::Monospace);
    ctx.set_fonts(fonts);
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, args: Args) -> Self {
        install_fonts(&cc.egui_ctx);
        let headless = args.screenshot.is_some() || args.self_test.is_some();
        let (last, theme) = if headless { (None, 0) } else { read_settings() };
        let demo = data::parse_flow(data::DEMO_TEXT).expect("embedded demo data must be valid");
        let mut app = App {
            ctx: cc.egui_ctx.clone(),
            args: args.clone(),
            flow: demo,
            source_label: "gömülü deneme verisi".into(),
            root: 0,
            root_pref: 0,
            expanded: HashSet::new(),
            depth: HashMap::new(),
            visible: vec![],
            target: HashMap::new(),
            cur: HashMap::new(),
            geo: HashMap::new(),
            needs_layout: true,
            pan: Vec2::ZERO,
            zoom: 1.0,
            goal: None,
            wheel: None,
            canvas: Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 700.0)),
            first_fit: true,
            selected: None,
            flash: None,
            search: None,
            toast: None,
            error: None,
            confirm_all: false,
            theme_pref: theme,
            frame: 0,
            shot_requested: false,
            hud_top: false,
            hud_minimap: false,
            hud_zoom: false,
            cards_drawn: 0,
            pills_drawn: 0,
            self_test_done: false,
            side_filter: String::new(),
            mode: Mode::default(),
            browser: crate::ui_decompile::DecompileBrowser::default(),
        };
        app.reset_root_from_flow();
        // file to open: explicit argument first, then the last opened file
        let wanted = args.open.clone().or(last);
        if let Some(p) = wanted {
            let explicit = args.open.is_some();
            app.open_path(&p, !explicit);
        }
        if let Some(id) = args.root.clone() {
            if let Some(&i) = app.flow.by_id.get(&id) {
                app.set_root(i);
            }
        }
        if args.expand_all {
            app.expand_all_now();
        }
        if let Some(folder) = args.folder.clone() {
            app.mode = Mode::Decompile;
            match crate::storage::load_folder(std::path::Path::new(&folder)) {
                Ok(loaded) => {
                    app.browser.set_loaded(loaded);
                    // `--select <label>` (Decompile): preselect the block when it exists.
                    if let Some(label) = args.select.clone() {
                        let exists = app
                            .browser
                            .loaded
                            .as_ref()
                            .is_some_and(|l| l.doc.block_by_label(&label).is_some());
                        if exists {
                            app.browser.select_block(&label);
                        }
                    }
                }
                Err(e) => app.error = Some(e),
            }
        }
        app
    }

    // ------------------------------------------------------------ loading

    fn reset_root_from_flow(&mut self) {
        let roots = self.flow.valid_roots();
        self.root_pref = 0;
        self.root = roots.first().copied().unwrap_or(0);
        self.expanded = self.default_expanded(self.root);
        self.selected = None;
        self.flash = None;
        self.geo.clear();
        self.cur.clear();
        self.target.clear();
        self.needs_layout = true;
        self.first_fit = true;
    }

    pub(crate) fn open_path(&mut self, path: &str, quiet: bool) {
        match std::fs::read(path) {
            Ok(bytes) => {
                let text = String::from_utf8_lossy(&bytes).to_string();
                self.load_text(&text, path, Some(path));
            }
            Err(e) => {
                if !quiet {
                    self.error = Some(format!("Dosya açılamadı ({path}): {e}"));
                }
            }
        }
    }

    /// Validates and, only if valid, replaces the current graph. A bad file shows
    /// a message and keeps what was on screen.
    pub(crate) fn load_text(&mut self, text: &str, label: &str, path: Option<&str>) -> bool {
        match data::parse_flow(text) {
            Ok(flow) => {
                self.flow = flow;
                self.source_label = std::path::Path::new(label)
                    .file_name()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| label.to_string());
                self.error = None;
                self.reset_root_from_flow();
                if let Some(p) = path {
                    write_settings(Some(p), self.theme_pref);
                }
                true
            }
            Err(e) => {
                self.error = Some(format!("{label}\n{e}"));
                false
            }
        }
    }

    pub(crate) fn pick_file(&mut self) {
        if let Some(p) = rfd::FileDialog::new()
            .add_filter("uw-flow JSON", &["json"])
            .pick_file()
        {
            self.open_path(&p.to_string_lossy(), false);
        }
    }

    // ------------------------------------------------------------ graph state

    /// Nodes that start open: the root and the next level, so 3 levels show.
    fn default_expanded(&self, root: usize) -> HashSet<usize> {
        let mut depth: HashMap<usize, usize> = HashMap::new();
        let mut q = VecDeque::new();
        depth.insert(root, 0);
        q.push_back(root);
        let mut set = HashSet::new();
        while let Some(n) = q.pop_front() {
            let d = depth[&n];
            if d + 1 >= DEFAULT_LEVELS {
                continue;
            }
            set.insert(n);
            for &c in &self.flow.children[n] {
                if !depth.contains_key(&c) {
                    depth.insert(c, d + 1);
                    q.push_back(c);
                }
            }
        }
        set
    }

    pub(crate) fn reachable_count(&self) -> usize {
        self.bfs_parents().len()
    }

    /// child -> parent over the whole graph from the current root (root maps to itself).
    pub(crate) fn bfs_parents(&self) -> HashMap<usize, usize> {
        let mut parent = HashMap::new();
        let mut q = VecDeque::new();
        parent.insert(self.root, self.root);
        q.push_back(self.root);
        while let Some(n) = q.pop_front() {
            for &c in &self.flow.children[n] {
                if !parent.contains_key(&c) {
                    parent.insert(c, n);
                    q.push_back(c);
                }
            }
        }
        parent
    }

    pub(crate) fn expand_all_now(&mut self) {
        let all: HashSet<usize> = self.bfs_parents().keys().copied().collect();
        self.expanded = all;
        self.needs_layout = true;
    }

    pub(crate) fn toggle_expand(&mut self, i: usize) {
        if self.expanded.contains(&i) {
            self.expanded.remove(&i);
        } else {
            self.expanded.insert(i);
        }
        self.needs_layout = true;
    }

    pub(crate) fn set_root(&mut self, idx: usize) {
        self.root = idx;
        self.expanded = self.default_expanded(idx);
        self.selected = None;
        self.needs_layout = true;
        self.first_fit = true;
        self.cur.clear();
    }

    fn measure(&self, i: usize) -> Geo {
        let n = &self.flow.nodes[i];
        let pal = palette(true);
        if n.stub {
            let g = self
                .ctx
                .fonts(|f| f.layout_no_wrap(n.id.clone(), FontId::monospace(11.5), pal.text));
            let mut w = 44.0 + g.size().x;
            let mut h = 30.0;
            if !n.summary_tr.is_empty() {
                // second line: what it is (cut to one line, at most PILL_SUM_W wide)
                let s = self.ctx.fonts(|f| f.layout_no_wrap(n.summary_tr.clone(), FontId::proportional(11.0), pal.muted));
                w = w.max((44.0 + s.size().x).min(PILL_SUM_W));
                h = 44.0;
            }
            return Geo { pill: true, w, h, title_h: 0.0, sum_h: 0.0 };
        }
        let job = title_job(&self.flow, i, TITLE_PX, CARD_W - 2.0 * PAD, &pal);
        let g = self.ctx.fonts(|f| f.layout_job(job));
        let title_h = g.size().y;
        let sum_h = if n.summary_tr.is_empty() {
            0.0
        } else {
            let job = summary_job(&n.summary_tr, 11.5, CARD_W - 2.0 * PAD, pal.muted);
            self.ctx.fonts(|f| f.layout_job(job)).size().y + 4.0
        };
        let mut h = PAD + title_h + 6.0 + ID_ROW + sum_h + PAD;
        if !n.options.is_empty() {
            h += 8.0 + OPT_H * n.options.len() as f32 - 4.0;
        }
        Geo { pill: false, w: CARD_W, h, title_h, sum_h }
    }

    /// Recompute which nodes are visible and where they go (only open cards are laid out).
    pub(crate) fn relayout(&mut self) {
        self.needs_layout = false;
        let mut depth: HashMap<usize, usize> = HashMap::new();
        let mut order = vec![self.root];
        let mut q = VecDeque::new();
        depth.insert(self.root, 0);
        q.push_back(self.root);
        while let Some(n) = q.pop_front() {
            if self.flow.nodes[n].stub || !self.expanded.contains(&n) {
                continue;
            }
            for &c in &self.flow.children[n] {
                if !depth.contains_key(&c) {
                    depth.insert(c, depth[&n] + 1);
                    order.push(c);
                    q.push_back(c);
                }
            }
        }
        for &i in &order {
            if !self.geo.contains_key(&i) {
                let g = self.measure(i);
                self.geo.insert(i, g);
            }
        }
        let local: HashMap<usize, usize> = order.iter().enumerate().map(|(k, &i)| (i, k)).collect();
        let items: Vec<Item> = order
            .iter()
            .map(|i| {
                let g = &self.geo[i];
                // left to right: the layout works top-down, so width and height swap
                Item { depth: depth[i], w: g.h + if g.pill { 0.0 } else { 26.0 }, h: g.w }
            })
            .collect();
        let mut edges = Vec::new();
        for (a, b, _) in &self.flow.edges {
            if let (Some(&la), Some(&lb)) = (local.get(a), local.get(b)) {
                edges.push((la, lb));
            }
        }
        let pos = layout::layout(&items, &edges);
        let mut target = HashMap::new();
        for (k, &i) in order.iter().enumerate() {
            // back from the transposed layout to (center_x, top_y)
            let g = &self.geo[&i];
            let full_h = g.h + if g.pill { 0.0 } else { 26.0 };
            let (across, along) = pos[k];
            target.insert(i, (along + g.w / 2.0, across - full_h / 2.0));
        }
        // new cards start at the card that opened them, so they slide out
        for &i in &order {
            if !self.cur.contains_key(&i) {
                let mut start = target[&i];
                for &ek in &self.flow.in_edges[i] {
                    let from = self.flow.edges[ek].0;
                    if let Some(p) = self.cur.get(&from) {
                        start = *p;
                        break;
                    }
                }
                self.cur.insert(i, start);
            }
        }
        self.cur.retain(|k, _| local.contains_key(k));
        self.target = target;
        self.depth = depth;
        self.visible = order;
    }

    // ------------------------------------------------------------ view maths

    pub(crate) fn world_to_screen(&self, p: (f32, f32)) -> Pos2 {
        self.canvas.min + self.pan + Vec2::new(p.0, p.1) * self.zoom
    }

    pub(crate) fn zoom_at(&mut self, anchor: Pos2, nz: f32) {
        let nz = nz.clamp(MIN_ZOOM, MAX_ZOOM);
        let rel = anchor - self.canvas.min;
        self.pan = rel - (rel - self.pan) * (nz / self.zoom);
        self.zoom = nz;
    }

    pub(crate) fn pan_by(&mut self, d: Vec2) {
        self.pan += d;
        self.goal = None;
    }

    pub(crate) fn node_world_rect(&self, i: usize) -> Rect {
        let g = self.geo[&i];
        let (x, y) = self.target.get(&i).copied().unwrap_or((0.0, 0.0));
        Rect::from_min_size(
            Pos2::new(x - g.w / 2.0, y),
            Vec2::new(g.w, g.h + if g.pill { 0.0 } else { 26.0 }),
        )
    }

    fn fit_rect(&self, world: Rect) -> (Vec2, f32) {
        let avail = self.canvas.size() - Vec2::splat(120.0);
        let z = (avail.x / world.width().max(1.0))
            .min(avail.y / world.height().max(1.0))
            .clamp(MIN_ZOOM, 1.0);
        let c = world.center();
        let pan = self.canvas.size() / 2.0 - Vec2::new(c.x, c.y) * z;
        (pan, z)
    }

    pub(crate) fn fit_all(&mut self, animate: bool) {
        if self.visible.is_empty() {
            return;
        }
        let mut r = Rect::NOTHING;
        for &i in &self.visible {
            r = r.union(self.node_world_rect(i));
        }
        let (pan, z) = self.fit_rect(r);
        self.apply_view(pan, z, animate);
    }

    pub(crate) fn fit_selected(&mut self) {
        let Some(s) = self.selected else {
            self.say("Önce bir kart seç");
            return;
        };
        if !self.visible.contains(&s) {
            return;
        }
        let mut r = self.node_world_rect(s);
        for &ek in self.flow.in_edges[s].iter().chain(self.flow.out_edges[s].iter()) {
            let (a, b, _) = &self.flow.edges[ek];
            for n in [a, b] {
                if self.visible.contains(n) {
                    r = r.union(self.node_world_rect(*n));
                }
            }
        }
        let (pan, z) = self.fit_rect(r);
        self.apply_view(pan, z, true);
    }

    pub(crate) fn apply_view(&mut self, pan: Vec2, z: f32, animate: bool) {
        self.wheel = None;
        if animate {
            self.goal = Some((pan, z));
        } else {
            self.goal = None;
            self.pan = pan;
            self.zoom = z;
        }
    }

    pub(crate) fn say(&mut self, msg: &str) {
        let now = self.ctx.input(|i| i.time);
        self.toast = Some((msg.to_string(), now + 1.8));
    }

    pub(crate) fn copy_id(&mut self, i: usize) {
        let id = self.flow.nodes[i].id.clone();
        self.ctx.copy_text(id.clone());
        self.say(&format!("kopyalandı: {id}"));
    }

    /// Make a node visible (opening its parents), select it, flash it and glide there.
    pub(crate) fn focus(&mut self, idx: usize) {
        if !self.visible.contains(&idx) {
            let parent = self.bfs_parents();
            if parent.contains_key(&idx) {
                let mut n = idx;
                while n != self.root {
                    let p = parent[&n];
                    self.expanded.insert(p);
                    n = p;
                }
                self.relayout();
            } else {
                let id = self.flow.nodes[idx].id.clone();
                self.set_root(idx);
                self.relayout();
                self.say(&format!("{id} bu kökten ulaşılamıyor; kök olarak açıldı"));
            }
        }
        self.selected = Some(idx);
        let now = self.ctx.input(|i| i.time);
        self.flash = Some((idx, now));
        let r = self.node_world_rect(idx);
        let z = self.zoom.clamp(0.8, 1.2);
        let c = r.center();
        let pan = self.canvas.size() / 2.0 - Vec2::new(c.x, c.y) * z;
        self.apply_view(pan, z, true);
    }

    /// Decompile self-test additions. `run_self_test` (canvas.rs) writes the base
    /// JSON with the flow steps; in Decompile mode the canvas never draws, so its
    /// hud/load steps cannot pass. Append the browser steps in the same shape and
    /// base the top-level `passed` on the decompile steps (flow steps stay as-is).
    fn augment_decompile_self_test(&self, path: &str) {
        let Ok(text) = std::fs::read_to_string(path) else { return };
        let Ok(mut out) = serde_json::from_str::<serde_json::Value>(&text) else { return };
        let Some(steps) = out.get_mut("steps").and_then(|s| s.as_array_mut()) else { return };

        let loaded = self.browser.loaded.as_ref();
        let load_ok = loaded.is_some();
        steps.push(serde_json::json!({
            "step": "decompile_load",
            "passed": load_ok,
            "detail": match loaded {
                Some(l) => format!("folder loaded from {}", l.uw_dir.display()),
                None => "no folder loaded (missing --folder or load error; see app error)".to_string(),
            },
        }));

        let (table_count, total_blocks, nonempty_texts, total_texts) = match loaded {
            Some(l) => (
                l.doc.tables.len(),
                l.doc.tables.values().map(|bs| bs.len()).sum::<usize>(),
                l.block_texts.values().filter(|t| !t.trim().is_empty()).count(),
                l.block_texts.len(),
            ),
            None => (0, 0, 0, 0),
        };
        let blocks_ok = load_ok && total_blocks > 0;
        steps.push(serde_json::json!({
            "step": "decompile_blocks",
            "passed": blocks_ok,
            "detail": format!("{total_blocks} blocks across {table_count} tables"),
        }));
        let texts_ok = load_ok && nonempty_texts > 0;
        steps.push(serde_json::json!({
            "step": "decompile_block_texts",
            "passed": texts_ok,
            "detail": format!("{nonempty_texts} non-empty block texts out of {total_texts} loaded"),
        }));

        let (select_ok, select_detail) = match &self.args.select {
            None => (true, "no --select given; default selection not checked".to_string()),
            Some(label) => match loaded {
                Some(l) => match l.doc.block_by_label(label) {
                    Some((table, block)) => {
                        // select_block applied: block selected and xref centered on its id
                        let selected_ok =
                            self.browser.selected_block.as_deref() == Some(label.as_str());
                        let centered_ok =
                            self.browser.xref_target.as_deref() == Some(block.id.as_str());
                        (
                            selected_ok && centered_ok,
                            format!(
                                "--select {label}: selected_block={:?}, xref center={:?} (block id {}, table {table})",
                                self.browser.selected_block, self.browser.xref_target, block.id
                            ),
                        )
                    }
                    None => (
                        false,
                        format!("--select {label}: no block with this label in the loaded doc"),
                    ),
                },
                None => (false, format!("--select {label}: nothing loaded to select from")),
            },
        };
        steps.push(serde_json::json!({
            "step": "decompile_select",
            "passed": select_ok,
            "detail": select_detail,
        }));

        let decompile_ok = load_ok && blocks_ok && texts_ok && select_ok;
        out["mode"] = serde_json::json!("decompile");
        out["passed"] = serde_json::json!(decompile_ok);
        if let Ok(pretty) = serde_json::to_string_pretty(&out) {
            let _ = std::fs::write(path, pretty);
        }
    }

    fn resolve_dark(&self, ctx: &Context) -> bool {
        match self.theme_pref {
            1 => true,
            2 => false,
            _ => ctx
                .input(|i| i.raw.system_theme)
                .map(|t| t == egui::Theme::Dark)
                .unwrap_or(true),
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.frame += 1;
        let dark = self.resolve_dark(ctx);
        let mut vis = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
        let pal = palette(dark);
        vis.panel_fill = if dark { Color32::from_rgb(33, 33, 33) } else { Color32::from_rgb(250, 250, 252) };
        vis.window_fill = vis.panel_fill;
        vis.selection.bg_fill = pal.accent;
        ctx.set_visuals(vis);

        // files dropped on the window
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        for f in dropped {
            if let Some(p) = f.path {
                self.open_path(&p.to_string_lossy(), false);
            } else if let Some(b) = f.bytes {
                let t = String::from_utf8_lossy(&b).to_string();
                self.load_text(&t, &f.name, None);
            }
        }

        // keyboard shortcuts: flow-only (Ctrl+K search, F / Shift+F fit);
        // in Decompile mode these keys stay with the browser (e.g. its filter field)
        let flow_mode = self.mode == Mode::Flow;
        if flow_mode && ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::K)) {
            self.search = Some(SearchState { query: String::new(), sel: 0, mode: SearchMode::Goto });
        }
        if self.search.is_none() && !ctx.wants_keyboard_input() {
            if flow_mode {
                if ctx.input_mut(|i| i.consume_key(Modifiers::SHIFT, Key::F)) {
                    self.fit_selected();
                } else if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F)) {
                    self.fit_all(true);
                }
            }
            if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
                match self.mode {
                    Mode::Flow => self.selected = None,
                    Mode::Decompile => {
                        self.browser.selected_block = None;
                        self.browser.selected_record = None;
                        self.browser.xref_target = None;
                    }
                }
            }
        }

        self.top_bar(ctx, &pal);
        match self.mode {
            Mode::Flow => {
                self.left_panel(ctx, &pal);
                self.side_panel(ctx, &pal);
                egui::CentralPanel::default()
                    .frame(egui::Frame::none())
                    .show(ctx, |ui| self.canvas_ui(ui));
            }
            Mode::Decompile => {
                self.browser.show(ctx, &pal);
            }
        }
        self.search_ui(ctx, &pal);
        self.overlays(ctx, &pal);

        // --- checks started by Craft Anything
        let headless = self.args.screenshot.is_some() || self.args.self_test.is_some();
        if headless {
            ctx.request_repaint();
        }
        if let Some(path) = self.args.self_test.clone() {
            if self.frame >= 20 && !self.self_test_done {
                self.self_test_done = true;
                self.run_self_test(&path);
                if self.mode == Mode::Decompile {
                    self.augment_decompile_self_test(&path);
                }
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        if let Some(path) = self.args.screenshot.clone() {
            if self.frame == 120 && !self.shot_requested {
                self.shot_requested = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot);
            }
            let img = ctx.input(|i| {
                i.events.iter().find_map(|e| match e {
                    egui::Event::Screenshot { image, .. } => Some(image.clone()),
                    _ => None,
                })
            });
            if let Some(img) = img {
                let [w, h] = img.size;
                let mut raw = Vec::with_capacity(w * h * 4);
                for p in &img.pixels {
                    raw.extend_from_slice(&p.to_array());
                }
                if let Some(parent) = std::path::Path::new(&path).parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                if let Some(buf) = image::RgbaImage::from_raw(w as u32, h as u32, raw) {
                    let _ = buf.save(&path);
                }
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }
}

// ---------------------------------------------------------------- helpers

pub(crate) fn tf(font_id: FontId, color: Color32) -> TextFormat {
    TextFormat { font_id, color, ..Default::default() }
}

pub(crate) fn single_line(s: &str, px: f32, mono: bool, wrap: f32, color: Color32) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap;
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let f = if mono { FontId::monospace(px) } else { FontId::proportional(px) };
    job.append(s, 0.0, tf(f, color));
    job
}

/// Card title: first ~90 characters of the game text; markup in grey; id if empty.
pub(crate) fn title_job(flow: &Flow, i: usize, px: f32, wrap: f32, pal: &Pal) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap;
    let t = flow.title_text(i);
    if t.trim().is_empty() {
        job.append(&flow.nodes[i].id, 0.0, tf(FontId::new(px, FontFamily::Proportional), pal.text));
        return job;
    }
    // runs of line breaks would make tall cards: keep single breaks only
    let compact: Vec<&str> = t.split('^').filter(|s| !s.trim().is_empty()).collect();
    let compact = compact.join("^");
    for p in text::pieces(&text::truncate(&compact, 90)) {
        job.append(
            &p.text,
            0.0,
            tf(FontId::new(px, FontFamily::Proportional), if p.markup { pal.muted } else { pal.text }),
        );
    }
    job
}

pub(crate) fn rich_game_text(s: &str, px: f32, pal: &Pal) -> LayoutJob {
    let mut job = LayoutJob::default();
    for p in text::pieces(s) {
        job.append(&p.text, 0.0, tf(FontId::proportional(px), if p.markup { pal.muted } else { pal.text }));
    }
    job
}

/// Widest a pill gets because of its description line.
pub(crate) const PILL_SUM_W: f32 = 340.0;

/// The description under a card's id: muted, at most two lines.
pub(crate) fn summary_job(text: &str, px: f32, width: f32, color: Color32) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = width;
    job.wrap.max_rows = 2;
    job.append(text, 0.0, egui::TextFormat { font_id: FontId::proportional(px), color, italics: true, ..Default::default() });
    job
}

/// A statement in plain words: its Turkish meaning (or the op name) and the code in brackets.
pub(crate) fn stmt_line(s: &crate::data::Stmt) -> (String, String) {
    let mut lead = String::new();
    if s.not {
        lead.push_str("DEĞİL: ");
    }
    let meaning = if s.text_tr.is_empty() { s.op.clone() } else { s.text_tr.clone() };
    let code = format!("{}{}({})", if s.not { "neg|" } else { "" }, s.op, s.args.join(", "));
    let tail = if s.or_next { "  — ya da:" } else { "" };
    (format!("{lead}{meaning}{tail}"), code)
}

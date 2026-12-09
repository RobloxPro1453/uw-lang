//! UI layer: the decompile browser (tree | UW text | xref). Renders engine/storage
//! state only — no disk access, no rules of its own. (The shell wiring lives in
//! `view.rs`; opening a folder is `panels.rs`' job.)
//!
//! Layout: three panes — left navigation tree (op blocks grouped by table, then
//! record ids grouped by table), centre text (UW text or a plain op listing), and
//! a right xref pane (who mentions the selected block's id, plus the block's own
//! outgoing references). Rendering is bounded per frame: tree sections cap at
//! [`ROW_CAP`] rows, xref/outgoing lists at [`XREF_CAP`].

use std::collections::HashSet;

use eframe::egui::{self, Context, FontId};

use crate::engine::{Arg, Block, HitKind, Op, RawopsDoc, Record};
use crate::storage::LoadedMod;
use crate::view::Pal;

/// Max rows rendered per tree section before the "… daha N …" overflow line.
const ROW_CAP: usize = 400;
/// Max rows rendered in the xref and outgoing-reference lists.
const XREF_CAP: usize = 300;
/// Long labels are cut to this many characters in the tree/xref rows.
const LABEL_MAX: usize = 38;
/// Id prefixes the engine normalises across forms (see `engine::normalize_ref`).
const KNOWN_REF_PREFIXES: [&str; 7] =
    ["script_", "menu_", "mnu_", "mst_", "mt_", "tab_", "tableau_"];

/// Browser state: what is loaded, what is selected, what the filter says.
#[derive(Default)]
pub struct DecompileBrowser {
    pub loaded: Option<LoadedMod>,
    pub filter: String,
    /// Selected block label ("scripts/game_start") — the stable cross-language-change key.
    pub selected_block: Option<String>,
    /// Selected record id (records pane).
    pub selected_record: Option<String>,
    /// Xref target being inspected (usually the selected block's id).
    pub xref_target: Option<String>,
    /// Cached xref hits keyed by (target, loaded folder): the doc scan is O(blocks x ops)
    /// and `show()` runs every frame, so it must not recompute per frame.
    xref_cache: Option<(String, std::path::PathBuf, Vec<crate::engine::XrefHit>)>,
}

impl DecompileBrowser {
    pub fn set_loaded(&mut self, loaded: LoadedMod) {
        self.loaded = Some(loaded);
        self.selected_block = None;
        self.selected_record = None;
        self.xref_target = None;
        self.xref_cache = None;
    }

    pub fn select_block(&mut self, label: &str) {
        self.selected_block = Some(label.to_string());
        if let Some(loaded) = &self.loaded {
            if let Some((_, block)) = loaded.doc.block_by_label(label) {
                self.xref_target = Some(block.id.clone());
            }
        }
    }

    /// Draws the three panes. Called from `App::update` in Decompile mode.
    pub fn show(&mut self, ctx: &Context, pal: &Pal) {
        // Clicks inside a pane are collected in locals and applied after that
        // pane closes (the panels.rs pattern), so a click is already reflected
        // in the panes drawn afterwards within the same frame.
        let sel_block = self.selected_block.clone();
        let sel_record = self.selected_record.clone();
        let mut filter = self.filter.clone();
        let mut clicked_block: Option<String> = None;
        let mut clicked_record: Option<String> = None;

        // ------------------------------------------------------------ left: tree
        egui::SidePanel::left("decompile_left")
            .default_width(300.0)
            .min_width(220.0)
            .max_width(560.0)
            .resizable(true)
            .frame(
                egui::Frame::none()
                    .fill(pal.bg)
                    .stroke(egui::Stroke::new(1.0, pal.border)),
            )
            .show(ctx, |ui| {
                ui.add_space(8.0);
                if self.loaded.is_none() {
                    ui.vertical_centered(|ui| {
                        ui.add_space(16.0);
                        ui.label(
                            egui::RichText::new(
                                "Decompile klasörü açmak için üstteki düğmeyi kullanın",
                            )
                            .color(pal.muted),
                        );
                    });
                } else {
                    ui.add(
                        egui::TextEdit::singleline(&mut filter)
                            .hint_text("süz: blok etiketi ya da kayıt kimliği")
                            .desired_width(f32::INFINITY),
                    );
                    ui.add_space(8.0);
                    let needle = filter.trim().to_lowercase();
                    let filtering = !needle.is_empty();
                    if let Some(loaded) = &self.loaded {
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                // Row renderers shared by the collapsing and
                                // filtering branches; they only record clicks.
                                let mut render_block_rows = |ui: &mut egui::Ui,
                                                             blocks: &[Block],
                                                             visible: &[usize],
                                                             shown: usize| {
                                    for &i in &visible[..shown] {
                                        let b = &blocks[i];
                                        let sel =
                                            sel_block.as_deref() == Some(b.label.as_str());
                                        let resp = ui.selectable_label(
                                            sel,
                                            egui::RichText::new(shorten(&b.label, LABEL_MAX))
                                                .monospace()
                                                .size(12.0),
                                        );
                                        if b.label.chars().count() > LABEL_MAX {
                                            resp.clone().on_hover_text(&b.label);
                                        }
                                        if resp.clicked() {
                                            clicked_block = Some(b.label.clone());
                                        }
                                    }
                                    if let Some(line) =
                                        overflow_line(blocks_source_len(visible, filtering, blocks.len()), shown, "blok")
                                    {
                                        ui.label(
                                            egui::RichText::new(line).small().color(pal.muted),
                                        );
                                    }
                                };
                                let mut render_record_rows = |ui: &mut egui::Ui,
                                                              records: &[Record],
                                                              visible: &[usize],
                                                              shown: usize| {
                                    for &i in &visible[..shown] {
                                        let r = &records[i];
                                        let sel =
                                            sel_record.as_deref() == Some(r.id.as_str());
                                        let resp = ui.selectable_label(
                                            sel,
                                            egui::RichText::new(shorten(&r.id, LABEL_MAX))
                                                .monospace()
                                                .size(12.0),
                                        );
                                        if r.id.chars().count() > LABEL_MAX {
                                            resp.clone().on_hover_text(&r.id);
                                        }
                                        if resp.clicked() {
                                            clicked_record = Some(r.id.clone());
                                        }
                                    }
                                    if let Some(line) =
                                        overflow_line(records_source_len(visible, filtering, records.len()), shown, "kayıt")
                                    {
                                        ui.label(
                                            egui::RichText::new(line).small().color(pal.muted),
                                        );
                                    }
                                };

                                let mut any_visible = false;

                                let show_blocks = !loaded.doc.tables.is_empty()
                                    && (!filtering
                                        || loaded.doc.tables.values().any(|blocks| {
                                            blocks.iter().any(|b| {
                                                matches_filter(&b.label, &needle)
                                                    || matches_filter(&b.id, &needle)
                                            })
                                        }));
                                if show_blocks {
                                    ui.label(
                                        egui::RichText::new("Bloklar")
                                            .small()
                                            .strong()
                                            .color(pal.muted),
                                    );
                                    ui.add_space(4.0);
                                    for (table, blocks) in &loaded.doc.tables {
                                        let visible: Vec<usize> = if filtering {
                                            blocks
                                                .iter()
                                                .enumerate()
                                                .filter(|(_, b)| {
                                                    matches_filter(&b.label, &needle)
                                                        || matches_filter(&b.id, &needle)
                                                })
                                                .map(|(i, _)| i)
                                                .collect()
                                        } else {
                                            (0..blocks.len().min(ROW_CAP)).collect()
                                        };
                                        if filtering && visible.is_empty() {
                                            continue;
                                        }
                                        any_visible = true;
                                        let source_total = blocks_source_len(
                                            &visible,
                                            filtering,
                                            blocks.len(),
                                        );
                                        let shown = source_total.min(ROW_CAP);
                                        let header = if filtering {
                                            format!("{table} · {source_total}/{} blok", blocks.len())
                                        } else {
                                            format!("{table} · {} blok", blocks.len())
                                        };
                                        if filtering {
                                            ui.label(
                                                egui::RichText::new(header)
                                                    .strong()
                                                    .color(pal.text),
                                            );
                                            render_block_rows(ui, blocks, &visible, shown);
                                        } else {
                                            egui::CollapsingHeader::new(header).show(ui, |ui| {
                                                render_block_rows(ui, blocks, &visible, shown);
                                            });
                                        }
                                        ui.add_space(4.0);
                                    }
                                    ui.add_space(8.0);
                                }

                                let show_records = !loaded.doc.records.is_empty()
                                    && (!filtering
                                        || loaded.doc.records.values().any(|records| {
                                            records
                                                .iter()
                                                .any(|r| matches_filter(&r.id, &needle))
                                        }));
                                if show_records {
                                    ui.label(
                                        egui::RichText::new("Kayıtlar")
                                            .small()
                                            .strong()
                                            .color(pal.muted),
                                    );
                                    ui.add_space(4.0);
                                    for (table, records) in &loaded.doc.records {
                                        let visible: Vec<usize> = if filtering {
                                            records
                                                .iter()
                                                .enumerate()
                                                .filter(|(_, r)| matches_filter(&r.id, &needle))
                                                .map(|(i, _)| i)
                                                .collect()
                                        } else {
                                            (0..records.len().min(ROW_CAP)).collect()
                                        };
                                        if filtering && visible.is_empty() {
                                            continue;
                                        }
                                        any_visible = true;
                                        let source_total = records_source_len(
                                            &visible,
                                            filtering,
                                            records.len(),
                                        );
                                        let shown = source_total.min(ROW_CAP);
                                        let header = if filtering {
                                            format!(
                                                "{table} · {source_total}/{} kayıt",
                                                records.len()
                                            )
                                        } else {
                                            format!("{table} · {} kayıt", records.len())
                                        };
                                        if filtering {
                                            ui.label(
                                                egui::RichText::new(header)
                                                    .strong()
                                                    .color(pal.text),
                                            );
                                            render_record_rows(ui, records, &visible, shown);
                                        } else {
                                            egui::CollapsingHeader::new(header).show(ui, |ui| {
                                                render_record_rows(
                                                    ui, records, &visible, shown,
                                                );
                                            });
                                        }
                                        ui.add_space(4.0);
                                    }
                                    ui.add_space(8.0);
                                }

                                if loaded.doc.tables.is_empty()
                                    && loaded.doc.records.is_empty()
                                {
                                    ui.label(
                                        egui::RichText::new("Bu klasörde tablo yok.")
                                            .color(pal.muted),
                                    );
                                } else if filtering && !any_visible {
                                    ui.label(
                                        egui::RichText::new("Eşleşme yok").color(pal.muted),
                                    );
                                }
                            });
                    }
                }
            });
        self.filter = filter;
        if let Some(label) = clicked_block {
            self.select_block(&label);
            self.selected_record = None;
        } else if let Some(id) = clicked_record {
            self.selected_record = Some(id);
            self.selected_block = None;
        }

        // ------------------------------------------------------------ right: xref
        let xref_target = self.xref_target.clone();
        // Xref hits are cached per (target, folder): recomputing them every frame would
        // rescan every operation in the mod on each repaint.
        let mut xref_hits: Vec<crate::engine::XrefHit> = Vec::new();
        if let (Some(target), Some(loaded)) = (&xref_target, &self.loaded) {
            let key_dir = loaded.uw_dir.clone();
            xref_hits = match &self.xref_cache {
                Some((t, d, h)) if *t == *target && *d == key_dir => h.clone(),
                _ => {
                    let h = loaded.doc.xrefs(target);
                    self.xref_cache = Some((target.clone(), key_dir, h.clone()));
                    h
                }
            };
        }
        let sel_block_now = self.selected_block.clone();
        let mut clicked_hit_block: Option<String> = None;
        let mut clicked_outgoing: Option<String> = None;
        egui::SidePanel::right("decompile_right")
            .default_width(300.0)
            .min_width(220.0)
            .max_width(560.0)
            .resizable(true)
            .frame(
                egui::Frame::none()
                    .fill(pal.bg)
                    .stroke(egui::Stroke::new(1.0, pal.border)),
            )
            .show(ctx, |ui| {
                ui.add_space(8.0);
                if self.loaded.is_none() {
                    ui.label(
                        egui::RichText::new(
                            "Decompile klasörü açılınca başvurular burada görünür.",
                        )
                        .color(pal.muted),
                    );
                } else if let Some(target) = &xref_target {
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            if let Some(loaded) = &self.loaded {
                                ui.label(
                                    egui::RichText::new(format!("Kim kullanıyor: {target}"))
                                        .strong()
                                        .color(pal.text),
                                );
                                ui.add_space(8.0);
                                let hits = &xref_hits;
                                if hits.is_empty() {
                                    ui.label(
                                        egui::RichText::new("Kayıt yok").color(pal.muted),
                                    );
                                } else {
                                    let shown = hits.len().min(XREF_CAP);
                                    for hit in &hits[..shown] {
                                        let badge_color = match hit.kind {
                                            HitKind::CallsScript => pal.accent,
                                            HitKind::JumpsToMenu => pal.warn,
                                            HitKind::Mentions => pal.muted,
                                        };
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                egui::RichText::new(kind_badge(&hit.kind))
                                                    .small()
                                                    .strong()
                                                    .background_color(badge_color)
                                                    .color(egui::Color32::WHITE),
                                            );
                                            let sel = sel_block_now.as_deref()
                                                == Some(hit.block_label.as_str());
                                            let resp = ui.selectable_label(
                                                sel,
                                                egui::RichText::new(format!(
                                                    "{} · {}",
                                                    hit.op_name, hit.block_label
                                                ))
                                                .monospace()
                                                .size(12.0),
                                            );
                                            if resp.clicked() {
                                                clicked_hit_block =
                                                    Some(hit.block_label.clone());
                                            }
                                        });
                                    }
                                    if let Some(line) =
                                        overflow_line(hits.len(), shown, "başvuru")
                                    {
                                        ui.label(
                                            egui::RichText::new(line)
                                                .small()
                                                .color(pal.muted),
                                        );
                                    }
                                }

                                if let Some(label) = &sel_block_now {
                                    if let Some((_, block)) =
                                        loaded.doc.block_by_label(label)
                                    {
                                        ui.add_space(12.0);
                                        ui.separator();
                                        ui.add_space(8.0);
                                        ui.label(
                                            egui::RichText::new("Bu bloğun başvuruları")
                                                .strong()
                                                .color(pal.text),
                                        );
                                        ui.add_space(8.0);
                                        let refs = outgoing_refs(block);
                                        if refs.is_empty() {
                                            ui.label(
                                                egui::RichText::new("Kayıt yok")
                                                    .color(pal.muted),
                                            );
                                        } else {
                                            let shown = refs.len().min(XREF_CAP);
                                            for r in &refs[..shown] {
                                                let sel = xref_target.as_deref()
                                                    == Some(r.as_str());
                                                let resp = ui.selectable_label(
                                                    sel,
                                                    egui::RichText::new(shorten(r, LABEL_MAX))
                                                        .monospace()
                                                        .size(12.0),
                                                );
                                                if r.chars().count() > LABEL_MAX {
                                                    resp.clone().on_hover_text(r.as_str());
                                                }
                                                if resp.clicked() {
                                                    clicked_outgoing = Some(r.clone());
                                                }
                                            }
                                            if let Some(line) =
                                                overflow_line(refs.len(), shown, "başvuru")
                                            {
                                                ui.label(
                                                    egui::RichText::new(line)
                                                        .small()
                                                        .color(pal.muted),
                                                );
                                            }
                                        }
                                    }
                                }
                            }
                        });
                } else {
                    ui.label(
                        egui::RichText::new(
                            "Bir blok seçince, ona başvuran bloklar burada görünür.",
                        )
                        .color(pal.muted),
                    );
                }
            });
        if let Some(label) = clicked_hit_block {
            self.select_block(&label);
            self.selected_record = None;
        }
        if let Some(target) = clicked_outgoing {
            self.xref_target = Some(target);
        }

        // ------------------------------------------------------------ centre: text
        let sel_block_now = self.selected_block.clone();
        let sel_record_now = self.selected_record.clone();
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(pal.bg))
            .show(ctx, |ui| {
                ui.add_space(8.0);
                let Some(loaded) = &self.loaded else {
                    ui.label(
                        egui::RichText::new(
                            "Decompile klasörü açılınca blok metinleri burada görünür.",
                        )
                        .color(pal.muted),
                    );
                    return;
                };
                if let Some(label) = &sel_block_now {
                    let found = loaded.doc.block_by_label(label);
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(label.as_str())
                                .strong()
                                .monospace()
                                .size(13.0)
                                .color(pal.text),
                        );
                        if let Some((_, block)) = found {
                            ui.label(
                                egui::RichText::new(format!("· {} işlem", block.ops.len()))
                                    .small()
                                    .color(pal.muted),
                            );
                            if !block.id.is_empty() {
                                ui.label(
                                    egui::RichText::new(format!("· kimlik: {}", block.id))
                                        .small()
                                        .color(pal.muted),
                                );
                            }
                        }
                    });
                    ui.add_space(8.0);
                    let listing;
                    let text: Option<&str> = if let Some(t) = loaded.block_texts.get(label) {
                        Some(t.as_str())
                    } else if let Some((_, block)) = found {
                        listing = format_block_listing(block);
                        Some(listing.as_str())
                    } else {
                        None
                    };
                    match text {
                        Some(t) => {
                            egui::ScrollArea::vertical()
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(t)
                                                .font(FontId::monospace(13.0))
                                                .color(pal.text),
                                        )
                                        .selectable(true),
                                    );
                                });
                        }
                        None => {
                            ui.label(
                                egui::RichText::new("(blok bulunamadı)").color(pal.muted),
                            );
                        }
                    }
                } else if let Some(id) = &sel_record_now {
                    let found = find_record(&loaded.doc, id);
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(id.as_str())
                                .strong()
                                .monospace()
                                .size(13.0)
                                .color(pal.text),
                        );
                        if let Some((table, _)) = found {
                            ui.label(
                                egui::RichText::new(format!("· tablo: {table}"))
                                    .small()
                                    .color(pal.muted),
                            );
                        }
                    });
                    ui.add_space(8.0);
                    let pretty;
                    let text: Option<&str> = if let Some(t) = loaded.record_texts.get(id) {
                        Some(t.as_str())
                    } else if let Some((_, record)) = found {
                        pretty = match serde_json::to_string_pretty(&record.value) {
                            Ok(s) => s,
                            Err(_) => record.value.to_string(),
                        };
                        Some(pretty.as_str())
                    } else {
                        None
                    };
                    match text {
                        Some(t) => {
                            egui::ScrollArea::vertical()
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(t)
                                                .font(FontId::monospace(13.0))
                                                .color(pal.text),
                                        )
                                        .selectable(true),
                                    );
                                });
                        }
                        None => {
                            ui.label(
                                egui::RichText::new("(kayıt metni ya da değeri bulunamadı)")
                                    .color(pal.muted),
                            );
                        }
                    }
                } else {
                    ui.label(
                        egui::RichText::new("Soldan bir blok ya da kayıt seçin.")
                            .color(pal.muted),
                    );
                }
            });
    }
}

/// Rows a section actually draws from: when filtering, `visible` holds every
/// match; otherwise `visible` is already capped, so the source total is the
/// full table length.
fn blocks_source_len(visible: &[usize], filtering: bool, total: usize) -> usize {
    row_source_len(visible, filtering, total)
}

fn records_source_len(visible: &[usize], filtering: bool, total: usize) -> usize {
    row_source_len(visible, filtering, total)
}

fn row_source_len(visible: &[usize], filtering: bool, total: usize) -> usize {
    if filtering {
        visible.len()
    } else {
        total
    }
}

/// Case-insensitive substring test for the tree filter. `needle_lower` must
/// already be lowercased by the caller (it is lowered once per frame, not per
/// row). An empty needle matches everything.
fn matches_filter(haystack: &str, needle_lower: &str) -> bool {
    if needle_lower.is_empty() {
        return true;
    }
    if haystack.is_ascii() && needle_lower.is_ascii() {
        let h = haystack.as_bytes();
        let n = needle_lower.as_bytes();
        if n.len() > h.len() {
            return false;
        }
        h.windows(n.len()).any(|w| w.eq_ignore_ascii_case(n))
    } else {
        haystack.to_lowercase().contains(needle_lower)
    }
}

/// Truncates to at most `max_chars` characters (char-boundary safe), ending
/// with `…` when cut.
fn shorten(s: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }
    if s.chars().count() <= max_chars {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max_chars - 1).collect();
    out.push('…');
    out
}

/// The dim overflow line shown when a list was capped, e.g. "… daha 5 kayıt
/// (filtreleyin)". `None` when everything was rendered.
fn overflow_line(total: usize, shown: usize, word: &str) -> Option<String> {
    if total > shown {
        Some(format!("… daha {} {word} (filtreleyin)", total - shown))
    } else {
        None
    }
}

/// One operand as plain text: integers in decimal, names as-is.
fn format_arg(arg: &Arg) -> String {
    match arg {
        Arg::Int(n) => n.to_string(),
        Arg::Str(s) => s.clone(),
    }
}

/// `name(arg1, arg2)` for one op.
fn format_op_line(op: &Op) -> String {
    let args: Vec<String> = op.args.iter().map(format_arg).collect();
    format!("{}({})", op.name, args.join(", "))
}

/// Fallback listing for a block with no UW text: one `name(args)` line per op.
fn format_block_listing(block: &Block) -> String {
    block
        .ops
        .iter()
        .map(format_op_line)
        .collect::<Vec<_>>()
        .join("\n")
}

/// Turkish badge text for an xref hit kind.
fn kind_badge(kind: &HitKind) -> &'static str {
    match kind {
        HitKind::CallsScript => "Çağrı",
        HitKind::JumpsToMenu => "Atlama",
        HitKind::Mentions => "Bahsetme",
    }
}

/// Does a string operand look like an id worth following as a reference?
fn looks_like_ref(s: &str) -> bool {
    !s.is_empty()
        && !s.chars().any(|c| c.is_whitespace())
        && (s.contains('_')
            || KNOWN_REF_PREFIXES.iter().any(|p| s.starts_with(*p)))
}

/// The block's own outgoing references: unique string operands that look like
/// ids, in first-appearance order.
fn outgoing_refs(block: &Block) -> Vec<String> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut out = Vec::new();
    for op in &block.ops {
        for arg in &op.args {
            if let Arg::Str(s) = arg {
                if looks_like_ref(s) && !seen.contains(s) {
                    seen.insert(s.clone());
                    out.push(s.clone());
                }
            }
        }
    }
    out
}

/// Finds a record by id across all record tables: (table, record).
fn find_record<'a>(doc: &'a RawopsDoc, id: &str) -> Option<(&'a str, &'a Record)> {
    for (table, records) in &doc.records {
        for record in records {
            if record.id == id {
                return Some((table, record));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn op(name: &str, args: Vec<Arg>) -> Op {
        Op { code: 0, name: name.to_string(), args }
    }

    #[test]
    fn filter_matches_case_insensitively() {
        assert!(matches_filter("Scripts/Game_Start", "game_start"));
        assert!(matches_filter("scripts/game_start", "GAME_START".to_lowercase().as_str()));
        assert!(matches_filter("anything", ""));
        assert!(!matches_filter("scripts/a", "zzz"));
        assert!(!matches_filter("ab", "abc"));
    }

    #[test]
    fn shorten_truncates_on_char_boundaries() {
        assert_eq!(shorten("script_a", 38), "script_a");
        let long = "x".repeat(50);
        let cut = shorten(&long, 10);
        assert_eq!(cut.chars().count(), 10);
        assert!(cut.ends_with('…'));
        assert_eq!(shorten("abc", 0), "");
    }

    #[test]
    fn overflow_line_only_when_capped() {
        assert_eq!(overflow_line(5, 5, "kayıt"), None);
        assert_eq!(overflow_line(3, 5, "kayıt"), None);
        let line = overflow_line(405, 400, "kayıt").expect("overflow reported");
        assert_eq!(line, "… daha 5 kayıt (filtreleyin)");
    }

    #[test]
    fn block_listing_formats_args() {
        let block = Block {
            id: "script_a".to_string(),
            label: "scripts/a".to_string(),
            ops: vec![
                op("assign", vec![Arg::Str("$g_x".to_string()), Arg::Int(3)]),
                op("call_script", vec![Arg::Str("script_b".to_string())]),
                op("return", vec![]),
            ],
        };
        assert_eq!(
            format_block_listing(&block),
            "assign($g_x, 3)\ncall_script(script_b)\nreturn()"
        );
    }

    #[test]
    fn ref_detection_and_outgoing_dedup() {
        assert!(looks_like_ref("script_b"));
        assert!(looks_like_ref("$g_x"));
        assert!(!looks_like_ref("plain"));
        assert!(!looks_like_ref("two words_x"));
        assert!(!looks_like_ref(""));

        let block = Block {
            id: "script_a".to_string(),
            label: "scripts/a".to_string(),
            ops: vec![
                op(
                    "call_script",
                    vec![Arg::Str("script_b".to_string()), Arg::Int(42)],
                ),
                op("assign", vec![Arg::Str("hello".to_string())]),
                op(
                    "call_script",
                    vec![
                        Arg::Str("script_c".to_string()),
                        Arg::Str("script_b".to_string()),
                    ],
                ),
            ],
        };
        assert_eq!(outgoing_refs(&block), vec!["script_b", "script_c"]);
    }

    #[test]
    fn kind_badges_are_turkish() {
        assert_eq!(kind_badge(&HitKind::CallsScript), "Çağrı");
        assert_eq!(kind_badge(&HitKind::JumpsToMenu), "Atlama");
        assert_eq!(kind_badge(&HitKind::Mentions), "Bahsetme");
    }

    #[test]
    fn find_record_searches_all_tables() {
        let v = json!({
            "format": "uw-rawops/1",
            "folder": "some/mod",
            "tables": {},
            "records": {"troops": [{"id": "trp_x", "value": ["x"]}]}
        });
        let doc = RawopsDoc::from_json(&v).expect("sample parses");
        let (table, record) = find_record(&doc, "trp_x").expect("found");
        assert_eq!(table, "troops");
        assert_eq!(record.id, "trp_x");
        assert!(find_record(&doc, "itm_missing").is_none());
    }

    #[test]
    fn row_source_len_uses_full_total_when_unfiltered() {
        let visible = vec![0, 1, 2];
        assert_eq!(row_source_len(&visible, true, 10), 3);
        assert_eq!(row_source_len(&visible, false, 10), 10);
    }
}

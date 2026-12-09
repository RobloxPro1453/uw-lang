//! Top bar, side panel, search box and dialogs.

use super::*;
use crate::data::op_label;
use eframe::egui::{Align2, Rounding, Sense, Stroke};

impl App {
    pub(super) fn top_bar(&mut self, ctx: &Context, pal: &Pal) {
        let mut open = false;
        let mut pick_decompile_folder = false;
        let mut new_mode: Option<Mode> = None;
        let mut new_root: Option<usize> = None;
        let mut start_search: Option<SearchMode> = None;
        let mut fit = false;
        let mut fit_sel = false;
        let mut all = false;
        let decompile_folder = match (&self.mode, &self.browser.loaded) {
            (Mode::Decompile, Some(loaded)) => loaded
                .uw_dir
                .parent()
                .and_then(|p| p.file_name())
                .map(|s| s.to_string_lossy().into_owned())
                .or_else(|| loaded.uw_dir.file_name().map(|s| s.to_string_lossy().into_owned()))
                .map(|name| format!("klasör: {name}")),
            _ => None,
        };
        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                if mode_tab(ui, "Akış", self.mode == Mode::Flow, pal) {
                    new_mode = Some(Mode::Flow);
                }
                if mode_tab(ui, "Decompile", self.mode == Mode::Decompile, pal) {
                    new_mode = Some(Mode::Decompile);
                }
                ui.separator();
                if self.mode == Mode::Flow && ui.button("Aç…").clicked() {
                    open = true;
                }
                if ui.button("Decompile klasörü aç…").clicked() {
                    pick_decompile_folder = true;
                }
                ui.label(egui::RichText::new(&self.source_label).color(pal.muted));
                if let Some(name) = &decompile_folder {
                    ui.label(egui::RichText::new(name).color(pal.muted));
                }
                ui.separator();
                if self.mode == Mode::Flow {
                ui.label("Kök:");
                let roots = self.flow.valid_roots();
                let label = if self.root_pref < roots.len() && roots[self.root_pref] == self.root {
                    self.flow.nodes[self.root].id.clone()
                } else {
                    format!("özel: {}", self.flow.nodes[self.root].id)
                };
                egui::ComboBox::from_id_salt("roots")
                    .selected_text(label)
                    .width(190.0)
                    .show_ui(ui, |ui| {
                        for (k, &r) in roots.iter().enumerate() {
                            let why = self
                                .flow
                                .roots
                                .iter()
                                .find(|x| x.id == self.flow.nodes[r].id)
                                .map(|x| x.why.clone())
                                .unwrap_or_default();
                            if ui
                                .selectable_label(r == self.root, &self.flow.nodes[r].id)
                                .on_hover_text(why)
                                .clicked()
                            {
                                self.root_pref = k;
                                new_root = Some(r);
                            }
                        }
                    });
                if ui.button("Düğümden başla…").clicked() {
                    start_search = Some(SearchMode::SetRoot);
                }
                if ui.button("Ara (Ctrl+K)").clicked() {
                    start_search = Some(SearchMode::Goto);
                }
                ui.separator();
                if ui.button("Sığdır (F)").clicked() {
                    fit = true;
                }
                if ui.button("Seçileni sığdır (Shift+F)").clicked() {
                    fit_sel = true;
                }
                if ui.button("Hepsini aç").clicked() {
                    all = true;
                }
                if ui.button("Sıfırla").clicked() {
                    new_root = Some(self.root);
                }
                }
                ui.separator();
                let names = ["Sistem teması", "Koyu", "Açık"];
                egui::ComboBox::from_id_salt("theme")
                    .selected_text(names[self.theme_pref as usize % 3])
                    .width(110.0)
                    .show_ui(ui, |ui| {
                        for (k, n) in names.iter().enumerate() {
                            if ui.selectable_value(&mut self.theme_pref, k as u8, *n).changed() {
                                write_settings(None, self.theme_pref);
                            }
                        }
                    });
            });
            ui.add_space(4.0);
        });
        egui::TopBottomPanel::top("crumb")
            .exact_height(36.0)
            .frame(egui::Frame::none().fill(pal.bg).inner_margin(egui::Margin::symmetric(14.0, 9.0)))
            .show(ctx, |ui| {
                let text = match self.mode {
                    Mode::Flow => {
                        let sel = self.selected.map(|i| self.flow.nodes[i].id.clone());
                        format!(
                            "{} / {}",
                            self.source_label,
                            sel.unwrap_or_else(|| self.flow.nodes[self.root].id.clone())
                        )
                    }
                    Mode::Decompile => self
                        .browser
                        .selected_block
                        .clone()
                        .or_else(|| self.browser.selected_record.clone())
                        .map(|s| format!("decompile / {s}"))
                        .unwrap_or_else(|| "decompile / seçim yok".to_string()),
                };
                ui.label(egui::RichText::new(text).size(12.0).color(pal.muted));
            });
        egui::TopBottomPanel::bottom("status")
            .exact_height(24.0)
            .frame(egui::Frame::none().fill(pal.bg).inner_margin(egui::Margin::symmetric(14.0, 4.0)))
            .show(ctx, |ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let text = match self.mode {
                        Mode::Flow => format!(
                            "{} düğüm  {} ok  {} kart görünür",
                            self.flow.nodes.len(),
                            self.flow.edges.len(),
                            self.visible.len()
                        ),
                        Mode::Decompile => match &self.browser.loaded {
                            Some(loaded) => {
                                let blocks: usize =
                                    loaded.doc.tables.values().map(|b| b.len()).sum();
                                let records: usize =
                                    loaded.doc.records.values().map(|r| r.len()).sum();
                                format!("{} blok  {} kayıt", blocks, records)
                            }
                            None => "decompile: klasör açık değil".to_string(),
                        },
                    };
                    ui.label(egui::RichText::new(text).size(11.0).color(pal.muted));
                });
            });
        self.hud_top = true;
        if let Some(m) = new_mode {
            self.mode = m;
        }
        if pick_decompile_folder {
            // Only on click: headless/screenshot mode never reaches here.
            if let Some(path) = rfd::FileDialog::new().pick_folder() {
                match crate::storage::load_folder(&path) {
                    Ok(loaded) => {
                        let n: usize =
                            loaded.doc.tables.values().map(|blocks| blocks.len()).sum();
                        self.browser.set_loaded(loaded);
                        self.mode = Mode::Decompile;
                        self.error = None;
                        self.say(&format!("{n} blok yüklendi"));
                    }
                    Err(e) => {
                        self.error = Some(e);
                    }
                }
            }
        }
        if open {
            self.pick_file();
        }
        if let Some(r) = new_root {
            self.set_root(r);
        }
        if let Some(m) = start_search {
            self.search = Some(SearchState { query: String::new(), sel: 0, mode: m });
        }
        if fit {
            self.fit_all(true);
        }
        if fit_sel {
            self.fit_selected();
        }
        if all {
            let n = self.reachable_count();
            if n > EXPAND_ALL_WARN {
                self.confirm_all = true;
            } else {
                self.expand_all_now();
            }
        }
    }


    /// Left sidebar: roots and a filterable list of every node (handy for 400 cards).
    pub(super) fn left_panel(&mut self, ctx: &Context, pal: &Pal) {
        let mut goto: Option<usize> = None;
        let mut root: Option<usize> = None;
        egui::SidePanel::left("left")
            .exact_width(277.0)
            .resizable(false)
            .show(ctx, |ui| {
                ui.add_space(8.0);
                ui.label(egui::RichText::new("Kökler").small().color(pal.muted));
                for (k, &r) in self.flow.valid_roots().iter().enumerate() {
                    let sel = r == self.root;
                    let resp = ui.selectable_label(sel, &self.flow.nodes[r].id);
                    let why = self.flow.roots.iter().find(|x| x.id == self.flow.nodes[r].id).map(|x| x.why.clone());
                    if let Some(w) = why {
                        resp.clone().on_hover_text(w);
                    }
                    if resp.clicked() {
                        self.root_pref = k;
                        root = Some(r);
                    }
                }
                ui.add_space(10.0);
                ui.label(egui::RichText::new("Düğümler").small().color(pal.muted));
                ui.add(
                    egui::TextEdit::singleline(&mut self.side_filter)
                        .hint_text("süz: iç ad ya da metin")
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(4.0);
                let hits: Vec<usize> = if self.side_filter.trim().is_empty() {
                    (0..self.flow.nodes.len()).filter(|&i| !self.flow.nodes[i].stub).take(300).collect()
                } else {
                    text::search(&self.flow, &self.side_filter, 300).into_iter().map(|h| h.idx).collect()
                };
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    for i in hits {
                        let n = &self.flow.nodes[i];
                        let (l, c) = kind_style(&n.kind);
                        let r = ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(l).color(c).strong());
                            // long ids (up to ~70 chars in Native) would widen the panel; shorten them
                            let shown = short_id(&n.id, 30);
                            let r = ui.selectable_label(self.selected == Some(i), egui::RichText::new(shown).monospace().size(12.0));
                            if n.id.chars().count() > 30 { r.on_hover_text(&n.id) } else { r }
                        });
                        if r.inner.clicked() {
                            goto = Some(i);
                        }
                    }
                });
            });
        if let Some(r) = root {
            self.set_root(r);
        }
        if let Some(g) = goto {
            self.focus(g);
        }
    }

    pub(super) fn side_panel(&mut self, ctx: &Context, pal: &Pal) {
        let Some(sel) = self.selected else { return };
        let mut goto: Option<usize> = None;
        let mut copy = false;
        let mut close = false;
        let flow = &self.flow;
        let n = &flow.nodes[sel];
        egui::SidePanel::right("side")
            .default_width(380.0)
            .min_width(300.0)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    ui.add_space(6.0);
                    // ---- 1. what screen this is
                    ui.horizontal(|ui| {
                        let (l, c) = kind_style(&n.kind);
                        ui.label(egui::RichText::new(format!(" {l} ")).background_color(c).color(Color32::WHITE).strong());
                        ui.label(egui::RichText::new(kind_word(&n.kind)).color(pal.muted));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("Kapat").on_hover_text("Esc").clicked() {
                                close = true;
                            }
                        });
                    });
                    ui.add_space(4.0);
                    let t = flow.title_text(sel);
                    if t.trim().is_empty() {
                        ui.label(egui::RichText::new("(oyunda metni yok)").color(pal.muted));
                    } else {
                        ui.add(egui::Label::new(rich_game_text(t, 16.0, pal)).wrap());
                    }
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(&n.id).monospace().strong().color(pal.accent));
                        if ui.small_button("Kopyala").on_hover_text("Modda bu adı yazarsın").clicked() {
                            copy = true;
                        }
                    });
                    if !n.source.is_empty() {
                        ui.label(egui::RichText::new(format!("tanım: {}", n.source)).small().color(pal.muted));
                    }
                    if let Some(c) = &n.changed {
                        ui.label(
                            egui::RichText::new(format!("değişiklik: {c}"))
                                .color(changed_color(&n.changed, pal).unwrap_or(pal.muted)),
                        );
                    }
                    if flow.is_impact(&n.id) {
                        ui.label(egui::RichText::new("artık hiçbir yerden açılmıyor").color(pal.bad));
                    }

                    // ---- 2. what it is, in plain words
                    if !n.summary_tr.is_empty() {
                        ui.add_space(10.0);
                        boxed(ui, pal, |ui| {
                            ui.label(egui::RichText::new("BU NE?").small().strong().color(pal.muted));
                            ui.add(egui::Label::new(egui::RichText::new(&n.summary_tr).size(14.0).strong().color(pal.text)).wrap());
                            if !n.detail_tr.is_empty() {
                                ui.add_space(2.0);
                                ui.add(egui::Label::new(egui::RichText::new(&n.detail_tr).size(12.5).color(pal.text)).wrap());
                            }
                            if n.confidence == "dusuk" {
                                ui.label(egui::RichText::new("Bu açıklamadan emin değiliz; kaynağa bak.").small().color(pal.warn));
                            }
                        });
                    }

                    // ---- 3. what happens as soon as it opens
                    let enter: Vec<usize> = flow.out_edges[sel]
                        .iter()
                        .copied()
                        .filter(|&k| flow.edges[k].2.option_index.is_none())
                        .collect();
                    if !enter.is_empty() || !n.on_enter_does.is_empty() {
                        section(ui, "AÇILINCA", None, pal);
                        boxed(ui, pal, |ui| {
                            for &k in &enter {
                                let (_, b, e) = &flow.edges[k];
                                if target_link(ui, &op_label(&e.op), &flow.nodes[*b].id, pal) {
                                    goto = Some(*b);
                                }
                            }
                            if !n.on_enter_does.is_empty() {
                                egui::CollapsingHeader::new(format!("Ne yapar? ({} adım)", n.on_enter_does.len()))
                                    .id_salt(("enter", sel))
                                    .default_open(enter.is_empty())
                                    .show(ui, |ui| steps(ui, &n.on_enter_does, pal));
                            }
                        });
                    }

                    // ---- 4. the buttons, one box each
                    if !n.options.is_empty() {
                        section(ui, "BUTONLAR", Some(n.options.len()), pal);
                        for o in &n.options {
                            boxed(ui, pal, |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(egui::RichText::new(format!("{}", o.index + 1)).strong().color(pal.muted));
                                    let txt = if o.text.trim().is_empty() { o.id.as_str() } else { o.text.as_str() };
                                    ui.add(egui::Label::new(rich_game_text(txt, 14.0, pal)).wrap())
                                        .on_hover_text(format!("iç ad: {}", o.id));
                                });
                                // where it leads: the most important line, clickable
                                for &k in &flow.out_edges[sel] {
                                    let (_, b, e) = &flow.edges[k];
                                    if e.option_index == Some(o.index)
                                        && target_link(ui, &op_label(&e.op), &flow.nodes[*b].id, pal)
                                    {
                                        goto = Some(*b);
                                    }
                                }
                                if o.conditional {
                                    ui.add_space(2.0);
                                    ui.label(egui::RichText::new("⚠ Yalnız şu durumda görünür:").size(12.0).color(pal.warn));
                                    steps(ui, &o.condition, pal);
                                }
                                if !o.does.is_empty() {
                                    egui::CollapsingHeader::new(
                                        egui::RichText::new(format!("Ne yapar? ({} adım)", o.does.len())).size(12.0),
                                    )
                                    .id_salt(("does", sel, o.index))
                                    .default_open(false)
                                    .show(ui, |ui| steps(ui, &o.does, pal));
                                }
                            });
                        }
                    }

                    // ---- 5. how you get here
                    ui.add_space(6.0);
                    egui::CollapsingHeader::new(
                        egui::RichText::new(format!("BURAYA NEREDEN GELİNİR ({})", flow.in_edges[sel].len()))
                            .small()
                            .strong()
                            .color(pal.muted),
                    )
                    .id_salt(("in", sel))
                    .default_open(flow.in_edges[sel].len() <= 6)
                    .show(ui, |ui| {
                        for &k in &flow.in_edges[sel] {
                            let (a, _, e) = &flow.edges[k];
                            let how = match e.option_index {
                                None => "açılışında".to_string(),
                                Some(oi) => flow.nodes[*a]
                                    .options
                                    .iter()
                                    .find(|o| o.index == oi)
                                    .map(|o| format!("\u{201c}{}\u{201d} butonu", text::preview(&o.text, 28)))
                                    .unwrap_or_default(),
                            };
                            if target_link(ui, &how, &flow.nodes[*a].id, pal) {
                                goto = Some(*a);
                            }
                        }
                    });
                    ui.add_space(16.0);
                });
            });
        if copy {
            self.copy_id(sel);
        }
        if close {
            self.selected = None;
        }
        if let Some(g) = goto {
            self.focus(g);
        }
    }

    pub(super) fn search_ui(&mut self, ctx: &Context, pal: &Pal) {
        let Some(mut st) = self.search.take() else { return };
        let mut choose: Option<usize> = None;
        let mut close = false;
        let hits = text::search(&self.flow, &st.query, 12);
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            close = true;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowDown)) && !hits.is_empty() {
            st.sel = (st.sel + 1).min(hits.len() - 1);
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowUp)) {
            st.sel = st.sel.saturating_sub(1);
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter)) {
            if let Some(h) = hits.get(st.sel) {
                choose = Some(h.idx);
            }
        }
        egui::Area::new(egui::Id::new("search"))
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_TOP, Vec2::new(0.0, 90.0))
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).inner_margin(12.0).show(ui, |ui| {
                    ui.set_width(560.0);
                    let title = if st.mode == SearchMode::SetRoot {
                        "Başlangıç düğümünü seç"
                    } else {
                        "Düğüm ara (iç ad ya da metin)"
                    };
                    ui.label(egui::RichText::new(title).small().color(pal.muted));
                    let te = ui.add(
                        egui::TextEdit::singleline(&mut st.query)
                            .hint_text("menu_start_phase_2, gender …")
                            .desired_width(f32::INFINITY),
                    );
                    te.request_focus();
                    if te.changed() {
                        st.sel = 0;
                    }
                    ui.add_space(6.0);
                    if hits.is_empty() && !st.query.trim().is_empty() {
                        ui.label(egui::RichText::new("Sonuç yok").color(pal.muted));
                    }
                    for (k, h) in hits.iter().enumerate() {
                        let n = &self.flow.nodes[h.idx];
                        let (l, c) = kind_style(&n.kind);
                        let row = ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(format!(" {l} "))
                                    .background_color(c)
                                    .color(Color32::WHITE),
                            );
                            ui.label(egui::RichText::new(&n.id).monospace().strong());
                            ui.label(egui::RichText::new(&n.kind).small().color(pal.muted));
                            ui.label(
                                egui::RichText::new(text::preview(self.flow.title_text(h.idx), 48))
                                    .color(pal.muted),
                            );
                        });
                        let r = row.response.rect.expand2(Vec2::new(6.0, 2.0));
                        let click = ui.interact(r, egui::Id::new(("hit", k)), Sense::click());
                        if k == st.sel {
                            ui.painter().rect_stroke(r, Rounding::same(5.0), Stroke::new(1.5, pal.accent));
                        }
                        if click.hovered() {
                            ui.painter()
                                .rect_filled(r, Rounding::same(5.0), pal.accent.gamma_multiply(0.12));
                        }
                        if click.clicked() {
                            choose = Some(h.idx);
                        }
                    }
                });
            });
        if let Some(idx) = choose {
            match st.mode {
                SearchMode::Goto => self.focus(idx),
                SearchMode::SetRoot => {
                    self.set_root(idx);
                    self.relayout();
                }
            }
            return;
        }
        if !close {
            self.search = Some(st);
        }
    }

    pub(super) fn overlays(&mut self, ctx: &Context, pal: &Pal) {
        let now = ctx.input(|i| i.time);
        if let Some((msg, until)) = self.toast.clone() {
            if now > until {
                self.toast = None;
            } else {
                egui::Area::new(egui::Id::new("toast"))
                    .order(egui::Order::Tooltip)
                    .anchor(Align2::CENTER_BOTTOM, Vec2::new(0.0, -28.0))
                    .show(ctx, |ui| {
                        egui::Frame::popup(ui.style()).show(ui, |ui| {
                            ui.label(egui::RichText::new(msg).color(pal.text));
                        });
                    });
                ctx.request_repaint();
            }
        }
        let mut dismiss = false;
        if let Some(err) = &self.error {
            egui::Window::new("Dosya yüklenemedi")
                .collapsible(false)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.set_max_width(520.0);
                    ui.label(egui::RichText::new(err).color(pal.bad));
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new("Önceki görünüm korundu.").small().color(pal.muted));
                    if ui.button("Tamam").clicked() {
                        dismiss = true;
                    }
                });
        }
        if dismiss {
            self.error = None;
        }
        if self.confirm_all {
            let n = self.reachable_count();
            let mut yes = false;
            let mut no = false;
            egui::Window::new("Hepsini aç?")
                .collapsible(false)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.label(format!("Bu {n} kart çizecek; yavaşlayabilir. Devam edilsin mi?"));
                    ui.horizontal(|ui| {
                        if ui.button("Evet, aç").clicked() {
                            yes = true;
                        }
                        if ui.button("Vazgeç").clicked() {
                            no = true;
                        }
                    });
                });
            if yes {
                self.expand_all_now();
                self.confirm_all = false;
            }
            if no {
                self.confirm_all = false;
            }
        }
    }
}

/// `id` cut to `max` characters with an ellipsis in the middle-right, so both ends stay readable.
pub(super) fn short_id(id: &str, max: usize) -> String {
    let n = id.chars().count();
    if n <= max {
        return id.to_string();
    }
    let head: String = id.chars().take(max - 7).collect();
    let tail: String = id.chars().skip(n - 6).collect();
    format!("{head}…{tail}")
}

/// One of the two top-level mode tabs; the selected tab is filled with the accent colour.
fn mode_tab(ui: &mut egui::Ui, label: &str, selected: bool, pal: &Pal) -> bool {
    let text = egui::RichText::new(label).color(if selected { Color32::WHITE } else { pal.text });
    let button = egui::Button::new(text);
    let button = if selected { button.fill(pal.accent) } else { button };
    ui.add(button).clicked()
}

/// A small grey capital heading with an optional count.
fn section(ui: &mut egui::Ui, title: &str, count: Option<usize>, pal: &Pal) {
    ui.add_space(12.0);
    let t = match count {
        Some(c) => format!("{title}  ({c})"),
        None => title.to_string(),
    };
    ui.label(egui::RichText::new(t).small().strong().color(pal.muted));
    ui.add_space(2.0);
}

/// A soft rounded box that groups one thing (a button, the description).
fn boxed(ui: &mut egui::Ui, pal: &Pal, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::none()
        .fill(pal.card)
        .stroke(Stroke::new(1.0, pal.border))
        .rounding(8.0)
        .inner_margin(egui::Margin::symmetric(10.0, 8.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        });
    ui.add_space(6.0);
}

/// "→ opens  menu_x": the action in words, the target as a clickable name.
fn target_link(ui: &mut egui::Ui, action: &str, target: &str, pal: &Pal) -> bool {
    let mut clicked = false;
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new(format!("→ {action}")).size(12.0).color(pal.muted));
        let r = ui.add(
            egui::Label::new(egui::RichText::new(target).monospace().size(12.0).color(pal.accent)).sense(Sense::click()),
        );
        if r.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        clicked = r.on_hover_text("oraya git").clicked();
    });
    clicked
}

/// Numbered steps: plain meaning, the exact code underneath in small grey.
fn steps(ui: &mut egui::Ui, list: &[crate::data::Stmt], pal: &Pal) {
    for (k, s) in list.iter().enumerate() {
        let (meaning, code) = super::stmt_line(s);
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new(format!("{}.", k + 1)).size(12.0).color(pal.muted));
            ui.add(egui::Label::new(egui::RichText::new(meaning).size(12.5).color(pal.text)).wrap());
        });
        ui.horizontal(|ui| {
            ui.add_space(18.0);
            ui.add(egui::Label::new(egui::RichText::new(code.clone()).monospace().size(10.5).color(pal.muted)).truncate())
                .on_hover_text(code);
        });
    }
}

/// The node kind in Turkish.
fn kind_word(kind: &str) -> &str {
    match kind {
        "menu" => "menü",
        "script" => "script (kod parçası)",
        "mission_template" => "görev şablonu",
        "scene" => "sahne",
        "presentation" => "özel ekran",
        "screen" => "oyun ekranı",
        other => other,
    }
}

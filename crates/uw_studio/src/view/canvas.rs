//! The infinite canvas: input, cards, arrows, minimap, and the scripted self test.

use super::*;
use crate::data::op_label;
use eframe::egui::{epaint::Shadow, Align2, Painter, Rounding, Sense, Shape, Stroke};

#[derive(Default)]
struct Hits {
    expanders: Vec<(Rect, usize)>,
    copies: Vec<(Rect, usize)>,
    /// "↩ target" tags of backward arrows: click = go to that card
    jumps: Vec<(Rect, usize)>,
}

struct EdgeDraw {
    k: usize,
    pts: Vec<Pos2>,
    back: bool,
}

fn bezier(a: Pos2, b: Pos2, c: Pos2, d: Pos2, t: f32) -> Pos2 {
    let u = 1.0 - t;
    let p = a.to_vec2() * (u * u * u)
        + b.to_vec2() * (3.0 * u * u * t)
        + c.to_vec2() * (3.0 * u * t * t)
        + d.to_vec2() * (t * t * t);
    p.to_pos2()
}

fn polyline_dist(pts: &[Pos2], p: Pos2) -> f32 {
    let mut best = f32::MAX;
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        let ab = b - a;
        let l2 = ab.length_sq();
        let t = if l2 < 1e-6 { 0.0 } else { ((p - a).dot(ab) / l2).clamp(0.0, 1.0) };
        best = best.min((a + ab * t - p).length());
    }
    best
}

impl App {
    /// Wheel zoom, touchpad pan/pinch, and the smooth animations of view and cards.
    fn handle_view_input(&mut self, ctx: &Context, over_canvas: bool) {
        let dt = ctx.input(|i| i.stable_dt).min(0.05);
        if over_canvas && self.search.is_none() {
            let pointer = ctx.pointer_hover_pos().unwrap_or(self.canvas.center());
            let events = ctx.input(|i| i.events.clone());
            for ev in events {
                if let egui::Event::MouseWheel { unit, delta, modifiers } = ev {
                    if modifiers.command || modifiers.ctrl {
                        continue; // pinch / ctrl+wheel arrive through zoom_delta below
                    }
                    match unit {
                        egui::MouseWheelUnit::Line => {
                            let base = self.wheel.map(|w| w.1).unwrap_or(self.zoom);
                            let nz = (base * 1.12f32.powf(delta.y)).clamp(MIN_ZOOM, MAX_ZOOM);
                            self.goal = None;
                            self.wheel = Some((pointer, nz));
                        }
                        _ => self.pan_by(delta), // two-finger scroll
                    }
                }
            }
            let zd = ctx.input(|i| i.zoom_delta());
            if (zd - 1.0).abs() > 1e-4 {
                self.goal = None;
                self.wheel = None;
                self.zoom_at(pointer, self.zoom * zd);
            }
        }
        if let Some((anchor, goal)) = self.wheel {
            let k = 1.0 - (-dt * 16.0).exp();
            let nz = self.zoom + (goal - self.zoom) * k;
            if (nz - goal).abs() < 0.001 {
                self.zoom_at(anchor, goal);
                self.wheel = None;
            } else {
                self.zoom_at(anchor, nz);
                ctx.request_repaint();
            }
        }
        if let Some((pan, z)) = self.goal {
            let k = 1.0 - (-dt * 10.0).exp();
            let lz = self.zoom.ln() + (z.ln() - self.zoom.ln()) * k;
            self.zoom = lz.exp();
            self.pan += (pan - self.pan) * k;
            if (self.pan - pan).length() < 0.5 && (self.zoom - z).abs() < 0.002 {
                self.pan = pan;
                self.zoom = z;
                self.goal = None;
            } else {
                ctx.request_repaint();
            }
        }
        // cards glide to their new places
        let k = 1.0 - (-dt * 12.0).exp();
        let mut moving = false;
        for (i, t) in &self.target {
            if let Some(c) = self.cur.get_mut(i) {
                let d = (t.0 - c.0, t.1 - c.1);
                if d.0.abs() + d.1.abs() > 0.4 {
                    c.0 += d.0 * k;
                    c.1 += d.1 * k;
                    moving = true;
                } else {
                    *c = *t;
                }
            }
        }
        if moving {
            ctx.request_repaint();
        }
    }

    fn rect_of(&self, i: usize, lod: bool) -> Rect {
        let g = self.geo[&i];
        let c = self.cur.get(&i).copied().unwrap_or((0.0, 0.0));
        let z = self.zoom;
        let top_left = self.world_to_screen((c.0 - g.w / 2.0, c.1));
        let h = if g.pill {
            g.h * z
        } else if lod {
            (g.lod_h() * z).max(36.0)
        } else {
            g.h * z
        };
        Rect::from_min_size(top_left, Vec2::new(g.w * z, h))
    }

    pub(super) fn canvas_ui(&mut self, ui: &mut egui::Ui) {
        let rect = ui.available_rect_before_wrap();
        self.canvas = rect;
        let ctx = ui.ctx().clone();
        let pal = palette(ui.visuals().dark_mode);
        if self.needs_layout {
            self.relayout();
        }
        // the side panels settle their width in the first frames: keep fitting until then
        if (self.first_fit || (self.frame < 8 && self.goal.is_none())) && !self.visible.is_empty() {
            self.first_fit = false;
            self.fit_all(false);
            // a whole tree fitted on screen can get so small that cards lose their buttons;
            // then open readable instead, with the root card at the left edge
            if self.zoom < 0.6 && self.visible.contains(&self.root) {
                let r = self.node_world_rect(self.root);
                self.zoom = 0.6;
                self.pan = Vec2::new(60.0 - r.left() * 0.6, self.canvas.height() / 2.0 - r.center().y * 0.6);
            }
            if let Some(id) = self.args.select.clone() {
                if let Some(&i) = self.flow.by_id.get(&id) {
                    self.selected = Some(i);
                }
            }
        }
        let resp = ui.interact(rect, egui::Id::new("canvas"), Sense::click_and_drag());
        let mm_rect = Rect::from_min_size(rect.right_bottom() - Vec2::new(222.0, 162.0), Vec2::new(210.0, 150.0));
        let mm_resp = ui.interact(mm_rect, egui::Id::new("minimap"), Sense::click_and_drag());
        let pointer_on_mm = ctx.pointer_hover_pos().map(|p| mm_rect.contains(p)).unwrap_or(false);
        self.handle_view_input(&ctx, resp.hovered() && !pointer_on_mm);
        // left, middle and right button drags all move the canvas
        if resp.dragged() && !mm_resp.dragged() && !pointer_on_mm {
            let d = ctx.input(|i| i.pointer.delta());
            self.pan_by(d);
            self.wheel = None;
        }

        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, pal.bg);
        let spacing = 32.0 * self.zoom;
        if spacing > 9.0 {
            let off = Vec2::new(self.pan.x.rem_euclid(spacing), self.pan.y.rem_euclid(spacing));
            let mut y = rect.top() + off.y;
            while y < rect.bottom() {
                let mut x = rect.left() + off.x;
                while x < rect.right() {
                    painter.circle_filled(Pos2::new(x, y), 1.1, pal.dot);
                    x += spacing;
                }
                y += spacing;
            }
        }

        let z = self.zoom;
        let lod = z < LOD_ZOOM;
        let view = rect.expand(300.0);
        let hover = ctx
            .pointer_hover_pos()
            .filter(|p| rect.contains(*p) && !pointer_on_mm && resp.hovered());

        let mut rects: HashMap<usize, Rect> = HashMap::new();
        for &i in &self.visible {
            rects.insert(i, self.rect_of(i, lod));
        }
        let hover_card = hover.and_then(|p| self.visible.iter().rev().find(|i| rects[i].contains(p)).copied());

        // arrows: smooth curves, leaving from the button's port. An arrow that goes back (to an
        // earlier column, the same column or the card itself) would loop across other cards, so it
        // is drawn only while one of its two cards is in focus; otherwise it is a "↩ target" tag.
        let focus_now = hover_card.or(self.selected);
        let mut back_tags: Vec<(Pos2, usize, usize, bool)> = Vec::new();
        let mut draws: Vec<EdgeDraw> = Vec::new();
        for (k, (a, b, e)) in self.flow.edges.iter().enumerate() {
            let (Some(ra), Some(rb)) = (rects.get(a), rects.get(b)) else { continue };
            let back = a == b || self.depth[b] <= self.depth[a];
            let s = self.source_point(*a, e.option_index, *ra, lod);
            // backward arrows are never drawn (they loop over other cards); the tag next to the
            // button names the target and lights up when either card is in focus
            if back {
                if !lod {
                    back_tags.push((s, *a, *b, focus_now == Some(*a) || focus_now == Some(*b)));
                }
                continue;
            }
            let (end, c1, c2);
            if !back {
                // left to right: leave the button's port, enter the next card at its header
                let ty = if self.geo[b].pill || lod {
                    rb.center().y
                } else {
                    rb.top() + (PAD + self.geo[b].title_h / 2.0).min(28.0) * z
                };
                end = Pos2::new(rb.left(), ty);
                let dx = ((end.x - s.x) * 0.5).max(40.0 * z.max(0.3));
                c1 = Pos2::new(s.x + dx, s.y);
                c2 = Pos2::new(end.x - dx, end.y);
            } else {
                // going back (to an earlier column or itself): arc over the top into the card's top
                let lift = (70.0 + ((a * 7 + b * 3 + k) % 5) as f32 * 18.0) * z.max(0.3);
                end = Pos2::new(rb.center().x + ((k % 7) as f32 - 3.0) * 10.0 * z, rb.top());
                let top = ra.top().min(rb.top()) - lift;
                c1 = Pos2::new(s.x + lift, top);
                c2 = Pos2::new(end.x, top);
            }
            let bbox = Rect::from_points(&[s, end, c1, c2]);
            if !bbox.intersects(view) {
                continue;
            }
            let pts: Vec<Pos2> = (0..=26).map(|t| bezier(s, c1, c2, end, t as f32 / 26.0)).collect();
            draws.push(EdgeDraw { k, pts, back });
        }
        let hover_edge = if hover_card.is_none() {
            hover.and_then(|p| {
                draws
                    .iter()
                    .map(|d| (polyline_dist(&d.pts, p), d.k))
                    .filter(|x| x.0 < 7.0)
                    .min_by(|a, b| a.0.partial_cmp(&b.0).unwrap())
                    .map(|x| x.1)
            })
        } else {
            None
        };
        let mut hl_nodes: HashSet<usize> = HashSet::new();
        if let Some(k) = hover_edge {
            hl_nodes.insert(self.flow.edges[k].0);
            hl_nodes.insert(self.flow.edges[k].1);
        }
        let focus_node = hover_card.or(self.selected);
        let any_hl = hover_edge.is_some() || focus_node.is_some();

        let mut label_jobs: Vec<(Pos2, usize, bool)> = Vec::new();
        for pass in 0..2 {
            for d in &draws {
                let (a, b, e) = &self.flow.edges[d.k];
                let hl = hover_edge == Some(d.k) || focus_node.map(|f| f == *a || f == *b).unwrap_or(false);
                if (pass == 1) != hl {
                    continue;
                }
                let base = changed_color(&e.changed, &pal).unwrap_or(if d.back { pal.edge_back } else { pal.edge });
                let col = if hover_edge == Some(d.k) {
                    pal.accent
                } else if hl {
                    base
                } else if any_hl {
                    base.gamma_multiply(0.35)
                } else {
                    base.gamma_multiply(0.8)
                };
                let w = if hover_edge == Some(d.k) {
                    3.0
                } else if hl {
                    2.4
                } else {
                    1.5
                };
                painter.add(Shape::line(d.pts.clone(), Stroke::new(w, col)));
                let n = d.pts.len();
                let tip = d.pts[n - 1];
                let dir = (tip - d.pts[n - 4]).normalized();
                let size = (9.0 * z).clamp(5.0, 12.0);
                let side = Vec2::new(-dir.y, dir.x);
                painter.add(Shape::convex_polygon(
                    vec![tip, tip - dir * size + side * size * 0.45, tip - dir * size - side * size * 0.45],
                    col,
                    Stroke::NONE,
                ));
                // "opens" is what almost every arrow does: say it only on the arrows in focus;
                // other actions (world map, runs a script...) always carry their label
                let plain = e.op == "jump_to_menu";
                if z >= 0.4 && (!plain || hover_edge == Some(d.k)) {
                    let at = if d.back { n / 2 } else { (n as f32 * 0.3) as usize };
                    label_jobs.push((d.pts[at], d.k, hover_edge == Some(d.k)));
                }
            }
        }

        // cards
        let mut hits = Hits::default();
        let t_now = ctx.input(|i| i.time);
        self.cards_drawn = 0;
        self.pills_drawn = 0;
        let order = self.visible.clone();
        for &i in &order {
            let r = rects[&i];
            if !r.expand(80.0).intersects(rect) {
                continue;
            }
            let highlighted = hl_nodes.contains(&i) || hover_card == Some(i);
            self.draw_node(&painter, i, r, z, lod, &pal, highlighted, &mut hits, t_now);
        }

        // "↩ target" tags of the backward arrows, right of their button's port
        let mut tag_x: HashMap<(i32, i32), f32> = HashMap::new();
        for (s, a, b, lit) in back_tags {
            let px = (10.5 * z).clamp(8.0, 12.5);
            let name = if a == b {
                "↻ yeniden".to_string()
            } else {
                format!("↩ {}", super::panels::short_id(&self.flow.nodes[b].id, 26))
            };
            let g = painter.layout_no_wrap(name, FontId::monospace(px), pal.muted);
            let key = (s.x.round() as i32, s.y.round() as i32);
            let x0 = *tag_x.get(&key).unwrap_or(&(s.x + 9.0 * z));
            let r = Rect::from_min_size(
                Pos2::new(x0, s.y - (g.size().y + 4.0) / 2.0),
                g.size() + Vec2::new(10.0, 4.0),
            );
            tag_x.insert(key, r.right() + 4.0);
            if !r.intersects(rect) {
                continue;
            }
            let hot = lit || hover.map(|p| r.contains(p)).unwrap_or(false);
            painter.rect_filled(r, Rounding::same(r.height() / 2.0), pal.bg);
            painter.rect_stroke(
                r,
                Rounding::same(r.height() / 2.0),
                Stroke::new(1.0, if hot { pal.accent } else { pal.edge_back.gamma_multiply(0.7) }),
            );
            painter.galley(r.min + Vec2::new(5.0, 2.0), g, if hot { pal.text } else { pal.muted });
            hits.jumps.push((r, b));
        }

        // arrow labels sit above the cards; a label that would cover an earlier one moves down
        let mut placed: Vec<Rect> = Vec::new();
        for (p, k, bold) in label_jobs {
            let (_, _, e) = &self.flow.edges[k];
            let px = (10.5 * z).clamp(9.0, 13.0);
            let g = painter.layout_no_wrap(op_label(&e.op), FontId::proportional(px), if bold { pal.text } else { pal.muted });
            let mut r = Rect::from_center_size(p, g.size() + Vec2::new(10.0, 4.0));
            for _ in 0..6 {
                if !placed.iter().any(|q| q.intersects(r)) {
                    break;
                }
                r = r.translate(Vec2::new(0.0, r.height() + 2.0));
            }
            placed.push(r);
            if !r.intersects(rect) {
                continue;
            }
            painter.rect_filled(r, Rounding::same(r.height() / 2.0), pal.bg.gamma_multiply(0.92));
            painter.rect_stroke(
                r,
                Rounding::same(r.height() / 2.0),
                Stroke::new(1.0, if bold { pal.accent } else { pal.border }),
            );
            painter.galley(r.center() - g.size() / 2.0, g, pal.muted);
        }

        // clicks
        if resp.clicked() && !pointer_on_mm {
            if let Some(p) = ctx.pointer_interact_pos() {
                if let Some((_, i)) = hits.expanders.iter().find(|(r, _)| r.contains(p)).copied() {
                    self.toggle_expand(i);
                } else if let Some((_, i)) = hits.copies.iter().find(|(r, _)| r.contains(p)).copied() {
                    self.copy_id(i);
                } else if let Some((_, i)) = hits.jumps.iter().find(|(r, _)| r.contains(p)).copied() {
                    self.focus(i);
                } else if let Some(i) = hover_card {
                    self.selected = Some(i);
                    if resp.double_clicked() {
                        self.open_menu_in_decompile(i);
                    }
                } else {
                    self.selected = None;
                }
            }
        }
        if let Some(p) = hover {
            let on_btn = hits.expanders.iter().any(|(r, _)| r.contains(p))
                || hits.copies.iter().any(|(r, _)| r.contains(p))
                || hits.jumps.iter().any(|(r, _)| r.contains(p));
            if on_btn {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            } else if resp.dragged() {
                ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
            }
        }

        self.draw_minimap(&painter, mm_rect, &mm_resp, &pal);
        self.hud_minimap = true;
        if let Some((_, t0)) = self.flash {
            if t_now - t0 < 1.8 {
                ctx.request_repaint();
            } else {
                self.flash = None;
            }
        }
        self.zoom_widget(&ctx, rect, &pal);
    }

    /// Flow -> Decompile sync (Ghidra pattern): open this node's `enter` block in the
    /// decompile browser. No loaded doc or no matching block = stay in Flow, no error.
    fn open_menu_in_decompile(&mut self, i: usize) {
        if self.mode != Mode::Flow {
            return;
        }
        let node_id = self.flow.nodes[i].id.clone();
        let label = {
            let Some(loaded) = self.browser.loaded.as_ref() else { return };
            let doc = &loaded.doc;
            let bare = node_id.strip_prefix("menu_").unwrap_or(&node_id);
            let candidate = format!("menus/{bare}/enter");
            if doc.block_by_label(&candidate).is_some() {
                candidate
            } else {
                let Some(blocks) = doc.tables.get("menus") else { return };
                let Some(block) = blocks.iter().find(|b| b.id == node_id && b.label.ends_with("/enter")) else {
                    return;
                };
                block.label.clone()
            }
        };
        self.mode = Mode::Decompile;
        self.browser.select_block(&label);
    }

    fn zoom_widget(&mut self, ctx: &Context, rect: Rect, pal: &Pal) {
        let mut fit = false;
        egui::Area::new(egui::Id::new("zoomw"))
            .order(egui::Order::Middle)
            .fixed_pos(rect.left_bottom() + Vec2::new(14.0, -46.0))
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).inner_margin(6.0).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if ui.small_button("−").clicked() {
                            let c = self.canvas.center();
                            self.goal = None;
                            self.zoom_at(c, self.zoom / 1.25);
                        }
                        ui.label(
                            egui::RichText::new(format!("{:.0}%", self.zoom * 100.0))
                                .monospace()
                                .color(pal.text),
                        );
                        if ui.small_button("+").clicked() {
                            let c = self.canvas.center();
                            self.goal = None;
                            self.zoom_at(c, self.zoom * 1.25);
                        }
                        if ui.small_button("Sığdır").clicked() {
                            fit = true;
                        }
                    });
                });
            });
        self.hud_zoom = true;
        if fit {
            self.fit_all(true);
        }
    }

    fn source_point(&self, a: usize, option_index: Option<i64>, r: Rect, lod: bool) -> Pos2 {
        let g = self.geo[&a];
        let z = self.zoom;
        if g.pill || lod {
            return Pos2::new(r.right(), r.center().y);
        }
        let title_y = r.top() + (PAD + g.title_h / 2.0) * z;
        match option_index {
            Some(oi) => match self.flow.nodes[a].options.iter().position(|o| o.index == oi) {
                Some(pos) => Pos2::new(
                    r.right(),
                    r.top() + (g.rows_y0() + OPT_H * pos as f32 + OPT_H / 2.0 - 2.0) * z,
                ),
                None => Pos2::new(r.right(), title_y),
            },
            None => Pos2::new(r.right(), title_y),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_node(
        &mut self,
        painter: &Painter,
        i: usize,
        r: Rect,
        z: f32,
        lod: bool,
        pal: &Pal,
        highlighted: bool,
        hits: &mut Hits,
        t_now: f64,
    ) {
        let node = &self.flow.nodes[i];
        let g = self.geo[&i];
        let selected = self.selected == Some(i);
        let ch = changed_color(&node.changed, pal);
        let impact = self.flow.is_impact(&node.id);
        let border = if selected {
            pal.accent
        } else if let Some(c) = ch {
            c
        } else if impact {
            pal.bad
        } else if highlighted {
            pal.accent.gamma_multiply(0.8)
        } else {
            pal.border
        };
        let bw = if selected {
            2.0
        } else if highlighted || ch.is_some() || impact {
            1.6
        } else {
            1.0
        };
        let round = if g.pill { r.height() / 2.0 } else { (10.0 * z).clamp(3.0, 12.0) };

        let sh = Shadow {
            offset: Vec2::new(0.0, 6.0 * z),
            blur: 18.0 * z,
            spread: 0.0,
            color: pal.shadow,
        };
        painter.add(sh.as_shape(r, Rounding::same(round)));
        painter.rect_filled(r, Rounding::same(round), pal.card);
        painter.rect_stroke(r, Rounding::same(round), Stroke::new(bw, border));

        if let Some((fi, t0)) = self.flash {
            if fi == i {
                let k = ((t_now - t0) / 1.8).clamp(0.0, 1.0) as f32;
                let pulse = (1.0 - k) * (0.6 + 0.4 * ((t_now * 8.0).sin() as f32).abs());
                painter.rect_stroke(
                    r.expand(5.0 * z.max(0.5)),
                    Rounding::same(round + 4.0),
                    Stroke::new(3.0, pal.accent.gamma_multiply(pulse)),
                );
            }
        }

        if g.pill {
            self.pills_drawn += 1;
            let (letter, col) = kind_style(&node.kind);
            let rr = r.height() * 0.36;
            let c = Pos2::new(r.left() + r.height() / 2.0, r.center().y);
            painter.circle_filled(c, rr, col);
            if rr > 4.0 {
                painter.text(c, Align2::CENTER_CENTER, letter, FontId::proportional(rr * 1.1), Color32::WHITE);
            }
            if z > 0.18 {
                let px = (11.5 * z).max(8.0);
                let gal = painter.layout_no_wrap(node.id.clone(), FontId::monospace(px), pal.text);
                let x = c.x + rr + 8.0 * z;
                if node.summary_tr.is_empty() || z < 0.45 {
                    painter.galley(Pos2::new(x, r.center().y - gal.size().y / 2.0), gal, pal.text);
                } else {
                    let top = r.top() + 6.0 * z;
                    let idh = gal.size().y;
                    painter.galley(Pos2::new(x, top), gal, pal.text);
                    let mut job = summary_job(&node.summary_tr, 11.0 * z, r.right() - x - 10.0 * z, pal.muted);
                    job.wrap.max_rows = 1;
                    job.wrap.break_anywhere = true;
                    let sg = painter.layout_job(job);
                    painter.galley(Pos2::new(x, top + idh + 2.0 * z), sg, pal.muted);
                }
            }
            return;
        }
        self.cards_drawn += 1;

        if lod {
            // far away: just the title, big enough to read
            if z > 0.06 {
                let px = (TITLE_PX * z).max(11.0);
                let mut job = title_job(&self.flow, i, px, r.width() - 12.0, pal);
                job.wrap.max_rows = 2;
                let gal = painter.layout_job(job);
                painter.galley(r.min + Vec2::new(6.0, 5.0), gal, pal.text);
            }
        } else {
            let job = title_job(&self.flow, i, TITLE_PX * z, (CARD_W - 2.0 * PAD) * z, pal);
            let gal = painter.layout_job(job);
            painter.galley(r.min + Vec2::new(PAD, PAD) * z, gal, pal.text);

            // internal name + copy button
            let id_y = r.top() + (PAD + g.title_h + 6.0) * z;
            let idg = painter.layout_job(single_line(&node.id, 11.0 * z, true, (CARD_W - 2.0 * PAD - 30.0) * z, pal.muted));
            let idw = idg.size().x;
            painter.galley(Pos2::new(r.left() + PAD * z, id_y + 2.0 * z), idg, pal.muted);
            let ic = Rect::from_min_size(
                Pos2::new(r.left() + PAD * z + idw + 8.0 * z, id_y + 3.0 * z),
                Vec2::splat(11.0 * z),
            );
            let st = Stroke::new((1.2 * z).max(0.8), pal.muted);
            painter.rect_stroke(ic.translate(Vec2::new(2.5, 0.0) * z), Rounding::same(2.0 * z), st);
            let front = ic.translate(Vec2::new(0.0, 2.5) * z);
            painter.rect_filled(front, Rounding::same(2.0 * z), pal.card);
            painter.rect_stroke(front, Rounding::same(2.0 * z), st);
            hits.copies.push((ic.expand(5.0 * z), i));

            // what this is, in plain Turkish (py/describe.py)
            if g.sum_h > 0.0 {
                let job = summary_job(&node.summary_tr, 11.5 * z, (CARD_W - 2.0 * PAD) * z, pal.muted);
                let sg = painter.layout_job(job);
                painter.galley(Pos2::new(r.left() + PAD * z, id_y + (ID_ROW + 2.0) * z), sg, pal.muted);
            }

            // port for arrows that leave when the screen opens
            let has_enter = self.flow.out_edges[i]
                .iter()
                .any(|&k| self.flow.edges[k].2.option_index.is_none());
            if has_enter {
                let c = Pos2::new(r.right(), r.top() + (PAD + g.title_h / 2.0) * z);
                painter.circle_filled(c, 4.5 * z.max(0.6), pal.accent);
            }

            if !node.options.is_empty() {
                let sy = r.top() + (g.rows_y0() - 6.0) * z;
                painter.line_segment(
                    [Pos2::new(r.left() + PAD * z, sy), Pos2::new(r.right() - PAD * z, sy)],
                    Stroke::new(1.0, pal.border),
                );
            }
            for (k, o) in node.options.iter().enumerate() {
                let top = r.top() + (g.rows_y0() + OPT_H * k as f32) * z;
                let mid = top + (OPT_H / 2.0 - 2.0) * z;
                let mut right_pad = 26.0;
                if o.conditional {
                    let bg = painter.layout_no_wrap("bazen görünür".into(), FontId::proportional(9.5 * z), pal.muted);
                    let br = Rect::from_center_size(
                        Pos2::new(r.right() - (right_pad + 6.0) * z - bg.size().x / 2.0 - 5.0 * z, mid),
                        bg.size() + Vec2::new(10.0 * z, 4.0 * z),
                    );
                    painter.rect_filled(br, Rounding::same(br.height() / 2.0), pal.warn.gamma_multiply(0.18));
                    painter.galley(br.center() - bg.size() / 2.0, bg, pal.warn);
                    right_pad += 10.0 + (br.width() / z);
                }
                let wrap = ((CARD_W - PAD - right_pad).max(40.0)) * z;
                let mut job = LayoutJob::default();
                job.wrap.max_width = wrap;
                job.wrap.max_rows = 1;
                job.wrap.break_anywhere = true;
                if o.text.trim().is_empty() {
                    job.append(&o.id, 0.0, tf(FontId::monospace(11.5 * z), pal.muted));
                } else {
                    for p in text::pieces(&text::preview(&o.text, 80)) {
                        job.append(
                            &p.text,
                            0.0,
                            tf(FontId::proportional(12.5 * z), if p.markup { pal.muted } else { pal.text }),
                        );
                    }
                }
                let og = painter.layout_job(job);
                painter.galley(Pos2::new(r.left() + PAD * z, mid - og.size().y / 2.0), og, pal.text);
                if !o.goes_to.is_empty() {
                    let c = Pos2::new(r.right(), mid);
                    painter.circle_filled(c, 4.2 * z.max(0.6), pal.card);
                    painter.circle_stroke(c, 4.2 * z.max(0.6), Stroke::new(1.6 * z.max(0.6), pal.accent));
                }
            }
        }

        // + / - toggle for the children
        if !self.flow.children[i].is_empty() {
            let c = Pos2::new(r.center().x, r.bottom() + 15.0 * z.max(0.5));
            let rad = 9.0 * z.max(0.55);
            let open = self.expanded.contains(&i);
            painter.circle_filled(c, rad, pal.card);
            painter.circle_stroke(c, rad, Stroke::new(1.2, if open { pal.accent } else { pal.border }));
            painter.text(
                c,
                Align2::CENTER_CENTER,
                if open { "−" } else { "+" },
                FontId::proportional(rad * 1.5),
                if open { pal.accent } else { pal.text },
            );
            if !open && z >= 0.5 {
                painter.text(
                    c + Vec2::new(rad + 6.0, 0.0),
                    Align2::LEFT_CENTER,
                    format!("{}", self.flow.children[i].len()),
                    FontId::proportional(10.5 * z.max(0.8)),
                    pal.muted,
                );
            }
            hits.expanders.push((Rect::from_center_size(c, Vec2::splat(rad * 2.0 + 6.0)), i));
        }
    }

    fn draw_minimap(&mut self, painter: &Painter, mm: Rect, resp: &egui::Response, pal: &Pal) {
        painter.rect_filled(mm, Rounding::same(8.0), pal.card.gamma_multiply(0.94));
        painter.rect_stroke(mm, Rounding::same(8.0), Stroke::new(1.0, pal.border));
        if self.visible.is_empty() {
            return;
        }
        let mut wb = Rect::NOTHING;
        for &i in &self.visible {
            wb = wb.union(self.node_world_rect(i));
        }
        // include the current view so the frame never leaves the map
        let vw_min = Pos2::new(-self.pan.x / self.zoom, -self.pan.y / self.zoom);
        let vw_max = vw_min + self.canvas.size() / self.zoom;
        let wb = wb.union(Rect::from_min_max(vw_min, vw_max)).expand(60.0);
        let inner = mm.shrink(6.0);
        let s = (inner.width() / wb.width()).min(inner.height() / wb.height());
        let origin = inner.center() - wb.center().to_vec2() * s;
        let to_mm = |p: Pos2| origin + p.to_vec2() * s;
        let painter = painter.with_clip_rect(mm);
        for &i in &self.visible {
            let r = self.node_world_rect(i);
            let (_, c) = kind_style(&self.flow.nodes[i].kind);
            let rr = Rect::from_min_max(to_mm(r.min), to_mm(r.max));
            let rr = Rect::from_center_size(rr.center(), rr.size().max(Vec2::splat(2.5)));
            painter.rect_filled(rr, Rounding::same(1.5), c.gamma_multiply(0.85));
        }
        let vr = Rect::from_min_max(to_mm(vw_min), to_mm(vw_max));
        painter.rect_filled(vr.intersect(mm), 0.0, pal.accent.gamma_multiply(0.10));
        painter.rect_stroke(vr, Rounding::same(2.0), Stroke::new(1.5, pal.accent));
        if resp.dragged() || resp.clicked() {
            if let Some(p) = self.ctx.input(|i| i.pointer.interact_pos()) {
                let w = (p - origin) / s;
                self.goal = None;
                self.wheel = None;
                self.pan = self.canvas.size() / 2.0 - w * self.zoom;
            }
        }
    }

    // ------------------------------------------------------------ self test

    pub(super) fn run_self_test(&mut self, path: &str) {
        let mut steps: Vec<serde_json::Value> = Vec::new();
        let mut push = |name: &str, ok: bool, detail: String| {
            steps.push(serde_json::json!({"step": name, "passed": ok, "detail": detail}));
        };
        let demo_ok = data::parse_flow(data::DEMO_TEXT).is_ok();
        let v2 = data::parse_flow(r#"{"format":"uw-flow/2","roots":[],"nodes":[],"edges":[]}"#);
        let nonodes = data::parse_flow(r#"{"format":"uw-flow/1","roots":[],"edges":[]}"#);
        push(
            "load",
            demo_ok && v2.is_err() && nonodes.is_err() && !self.visible.is_empty(),
            format!(
                "demo valid: {demo_ok}; v2 rejected: {}; missing nodes rejected: {}; {} cards visible from root {}",
                v2.is_err(),
                nonodes.is_err(),
                self.visible.len(),
                self.flow.nodes[self.root].id
            ),
        );
        // move: pan and zoom the canvas
        let (p0, z0) = (self.pan, self.zoom);
        self.pan_by(Vec2::new(120.0, 40.0));
        let anchor = self.canvas.center();
        self.zoom_at(anchor, self.zoom * 1.5);
        let moved = (self.pan - p0).length();
        push(
            "move",
            moved > 50.0 && self.zoom > z0,
            format!("canvas moved {:.0} px, zoom {:.0}% -> {:.0}%", moved, z0 * 100.0, self.zoom * 100.0),
        );
        // act: select a card, open its children, search, jump
        self.relayout();
        let before = self.visible.len();
        let mut act_ok = false;
        let mut detail = String::from("demo node missing");
        if let Some(bg) = self.flow.by_id.get("menu_demo_background").copied() {
            self.selected = Some(bg);
            self.toggle_expand(bg);
            self.relayout();
            let after = self.visible.len();
            let hits = text::search(&self.flow, "calradia", 5);
            let found = hits.first().map(|h| self.flow.nodes[h.idx].id.clone()).unwrap_or_default();
            if let Some(h) = hits.first() {
                self.focus(h.idx);
            }
            act_ok = after > before && found == "menu_demo_after_creation" && self.selected.is_some();
            detail = format!(
                "selected a card, opened its children ({before} -> {after} cards), search 'calradia' found {found}, jumped to it"
            );
        }
        push("act", act_ok, detail);
        let hud_ok = self.hud_top && self.hud_minimap && self.hud_zoom && self.cards_drawn > 0;
        push(
            "hud",
            hud_ok,
            format!(
                "top bar, zoom %, minimap drawn; {} cards and {} pills on screen at last frame",
                self.cards_drawn, self.pills_drawn
            ),
        );
        let all_ok = steps.iter().all(|s| s["passed"] == true);
        let out = serde_json::json!({"version": 1, "steps": steps, "passed": all_ok});
        let _ = std::fs::write(path, serde_json::to_string_pretty(&out).unwrap());
    }
}

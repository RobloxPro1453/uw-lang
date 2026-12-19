//! Always-up HUD screens: an ordinary `screen` drawn with the `std/ui.uw` helpers (`ui.bar`,
//! `ui.text_at`, `ui.panel`, …) in its `on load`/`on run`, kept up by `ui.keep_alive` from an
//! `every frame` block. The compiler builds no hidden HUD presentation of its own any more: the
//! declarative `ui.bar <name> { … }` / `ui.text <name> { … }` items are gone (the parser refuses
//! them, naming these helpers), and the screen-units numbers the helpers divide by 1000 — screen
//! 1000x750, margin 20, white plane 1/50 of a unit, label gap 4 — live in `std/ui.uw` as ordinary
//! UW. The engine shows ONE presentation at a time, so `keep_alive` cannot defer to everything
//! else inside the helper: the owning feature guards its call while its own other screen must
//! win (`if not game.is_presentation_active(<screen>) { ui.keep_alive(<hud>) }`), exactly as the
//! `std/ui.uw` doc there says.

use super::*;

use std::collections::{BTreeMap, BTreeSet};

use crate::ast::{Ident, Item, RecordHandler, Wait as AstWait};

/// Provenance of a local that holds an overlay (`ui`), for the UI trap warnings of U06
/// (STD_UI_TASARIM §6): which overlay maker produced it, when that is one with a known trap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum UiOrigin {
    GameButton,
    NumberBox,
    Listbox,
    ImageButton,
    /// Any other overlay (`ui.text`, `ui.mesh`, `ui.button`, a `: ui` parameter, …).
    OtherUi,
}

/// Lexical scopes of the UI warning walk, innermost last. A declared name maps to the overlay
/// origin it currently holds; `None` records a declared non-overlay name (so it also shadows
/// `ui`/`mesh` namespaces).
type UiScopes = Vec<BTreeMap<String, Option<UiOrigin>>>;

/// What written code is being lowered right now, for engine rules that depend on the screen context
/// (a presentation's triggers, a game menu's blocks, or code outside both).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum CodeContext {
    #[default]
    Other,
    /// A `screen`'s handler: one presentation trigger (`ti_on_presentation_*`).
    Screen,
    /// A game menu's blocks: `menu`'s `on enter`, its option conditions/consequences, an
    /// `on menu.<name>.enter` block, or an `extend menu.<name>` option.
    Menu,
}

impl Ctx<'_> {
    /// Runs `f` with `context` as the code context, restoring the previous one even when `f` fails.
    pub(super) fn in_code_context<T>(
        &mut self,
        context: CodeContext,
        f: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let previous = std::mem::replace(&mut self.code_context, context);
        let result = f(self);
        self.code_context = previous;
        result
    }

    /// Checks an emitted operation against the context it is written in. Warnings only: the
    /// operation itself is the kit's own word and stays in the output.
    pub(super) fn note_engine_context(&mut self, name: &str, span: Span) {
        if span.line == 0 {
            return;
        }
        let message = match (name, self.code_context) {
            ("change_screen_map", CodeContext::Screen) => {
                "`screen.map()` inside a screen: a screen opened from a game menu comes back to that menu \
                 instead of the map (no Native presentation calls `change_screen_map`)\n\
                 help: close the screen with `presentation.duration = 0`, then leave with `screen.return()` \
                 (`change_screen_return`, as Native's `prsnt_retirement` does) or `jump()` to a menu whose \
                 `on enter` calls `screen.map()` (Native's `auto_return_to_map`)"
            }
            ("start_background_presentation", CodeContext::Menu) => {
                "`start_background()` (`start_background_presentation`) is documented for game menus only \
                 (header_operations.py:364), but in the experiment it never appeared (deney 14/14B; \
                 UI_KALIBRASYON §3: hiç görünmedi) and it is not a reliable way to show a screen from a menu\n\
                 help: show the screen with `.start()` (`start_presentation`) — Native opens its menu screens \
                 that way — and close it with `presentation.duration = 0`. Evidence: UI_KALIBRASYON §3 \
                 deney 14/14B (hiç görünmedi)"
            }
            ("start_background_presentation", _) => {
                "`start_background()` (`start_background_presentation`) can only be used in game menus \
                 (header_operations.py:364), and in the experiment it never appeared (deney 14/14B; \
                 UI_KALIBRASYON §3: hiç görünmedi), so no screen appears here\n\
                 help: show the screen with `.start()` (`start_presentation`) instead; inside a game menu it \
                 opens over the menu. Evidence: UI_KALIBRASYON §3 deney 14/14B (hiç görünmedi)"
            }
            _ => return,
        };
        self.push_ui_warning(span, message);
    }

    /// Pushes one lowering warning once per file/line/message (the dedup rule of
    /// [`Ctx::note_engine_context`]).
    fn push_ui_warning(&mut self, span: Span, message: &str) {
        if span.line == 0 {
            return;
        }
        let warning = self.error(span, message);
        if !self
            .item_warnings
            .iter()
            .any(|w| w.file == warning.file && w.line == warning.line && w.message == warning.message)
        {
            self.item_warnings.push(warning);
        }
    }

    /// U06 (STD_UI_TASARIM §6): warnings for measured Warband 1.174 UI traps. The checks run on
    /// the written AST of every item before it is lowered, so they can see the overlay a local
    /// was made from and the written coordinates. They never change lowering: every operation is
    /// still emitted as written. The `std/*.uw` library is skipped — its helpers know the traps
    /// and must stay warning-free when lowered.
    pub(super) fn note_ui_item_warnings(&mut self, item: &Item) {
        if self.path.starts_with("std/") {
            return;
        }
        match item {
            Item::Fn {
                params,
                param_kinds,
                body,
                ..
            } => {
                let mut scopes: UiScopes = vec![BTreeMap::new()];
                Self::ui_bind_params(&mut scopes, params, param_kinds);
                self.walk_ui_block(body, &mut scopes);
            }
            Item::Screen { handlers, .. } => {
                for handler in handlers {
                    let mut scopes: UiScopes = vec![BTreeMap::new()];
                    // A screen event's bound name always receives the presentation's overlay trigger param.
                    if let Some(bound) = &handler.bound {
                        scopes[0].insert(bound.text.clone(), Some(UiOrigin::OtherUi));
                    }
                    self.walk_ui_block(&handler.body, &mut scopes);
                }
            }
            Item::On {
                bound,
                bound_kind,
                more,
                when,
                max,
                body,
                ..
            } => {
                let mut scopes: UiScopes = vec![BTreeMap::new()];
                if let Some(bound) = bound {
                    scopes[0].insert(bound.text.clone(), Self::ui_kind_origin(bound_kind.as_ref()));
                }
                for (name, kind) in more {
                    scopes[0].insert(name.text.clone(), Self::ui_kind_origin(kind.as_ref()));
                }
                if let Some(when) = when {
                    self.walk_ui_expr(when, &mut scopes);
                }
                if let Some(max) = max {
                    self.walk_ui_expr(max, &mut scopes);
                }
                self.walk_ui_block(body, &mut scopes);
            }
            Item::Every {
                period,
                when,
                body,
                ..
            } => {
                let mut scopes: UiScopes = vec![BTreeMap::new()];
                self.walk_ui_expr(period, &mut scopes);
                if let Some(when) = when {
                    self.walk_ui_expr(when, &mut scopes);
                }
                self.walk_ui_block(body, &mut scopes);
            }
            Item::Menu {
                handlers, options, ..
            } => {
                for handler in handlers {
                    let mut scopes: UiScopes = vec![BTreeMap::new()];
                    if let Some(bound) = &handler.bound {
                        scopes[0].insert(bound.text.clone(), None);
                    }
                    self.walk_ui_block(&handler.body, &mut scopes);
                }
                self.walk_ui_menu_options(options);
            }
            Item::Extend { options, .. } => self.walk_ui_menu_options(options),
            Item::Talk {
                text, when, body, ..
            } => {
                let mut scopes: UiScopes = vec![BTreeMap::new()];
                self.walk_ui_expr(text, &mut scopes);
                if let Some(when) = when {
                    self.walk_ui_expr(when, &mut scopes);
                }
                self.walk_ui_block(body, &mut scopes);
            }
            Item::NewRecord { handlers, .. } => {
                for handler in handlers {
                    let mut scopes: UiScopes = vec![BTreeMap::new()];
                    match handler {
                        RecordHandler::On {
                            bound,
                            bound_kind,
                            when,
                            body,
                            ..
                        } => {
                            if let Some(bound) = bound {
                                scopes[0].insert(
                                    bound.text.clone(),
                                    Self::ui_kind_origin(bound_kind.as_ref()),
                                );
                            }
                            if let Some(when) = when {
                                self.walk_ui_expr(when, &mut scopes);
                            }
                            self.walk_ui_block(body, &mut scopes);
                        }
                        RecordHandler::Every {
                            period, when, body, ..
                        } => {
                            self.walk_ui_expr(period, &mut scopes);
                            if let Some(when) = when {
                                self.walk_ui_expr(when, &mut scopes);
                            }
                            self.walk_ui_block(body, &mut scopes);
                        }
                    }
                }
            }
            Item::Override {
                params,
                param_kinds,
                text,
                when,
                body,
                ..
            } => {
                let mut scopes: UiScopes = vec![BTreeMap::new()];
                Self::ui_bind_params(&mut scopes, params, param_kinds);
                if let Some(text) = text {
                    self.walk_ui_expr(text, &mut scopes);
                }
                if let Some(when) = when {
                    self.walk_ui_expr(when, &mut scopes);
                }
                if let Some(body) = body {
                    self.walk_ui_block(body, &mut scopes);
                }
            }
            Item::Const { .. } | Item::Var(_) | Item::Event { .. } | Item::Class { .. } => {}
        }
    }

    fn ui_bind_params(scopes: &mut UiScopes, params: &[Ident], kinds: &[Option<Ident>]) {
        let Some(scope) = scopes.last_mut() else { return };
        for (index, param) in params.iter().enumerate() {
            let kind = kinds.get(index).and_then(|kind| kind.as_ref());
            scope.insert(param.text.clone(), Self::ui_kind_origin(kind));
        }
    }

    fn ui_kind_origin(kind: Option<&Ident>) -> Option<UiOrigin> {
        (kind.is_some_and(|kind| kind.text == "ui")).then_some(UiOrigin::OtherUi)
    }

    fn walk_ui_menu_options(&mut self, options: &[crate::ast::MenuOption]) {
        for option in options {
            let mut scopes: UiScopes = vec![BTreeMap::new()];
            self.walk_ui_expr(&option.text, &mut scopes);
            if let Some(when) = &option.when {
                self.walk_ui_expr(when, &mut scopes);
            }
            self.walk_ui_block(&option.body, &mut scopes);
        }
    }

    fn walk_ui_block(&mut self, body: &Block, scopes: &mut UiScopes) {
        scopes.push(BTreeMap::new());
        for stmt in body {
            self.walk_ui_stmt(stmt, scopes);
        }
        scopes.pop();
    }

    fn walk_ui_stmt(&mut self, stmt: &Stmt, scopes: &mut UiScopes) {
        match stmt {
            Stmt::Let { name, value, .. } => {
                self.walk_ui_expr(value, scopes);
                let origin = self.ui_origin_of_expr(value, scopes);
                if let Some(scope) = scopes.last_mut() {
                    scope.insert(name.text.clone(), origin);
                }
            }
            Stmt::LetTuple { names, value, .. } => {
                self.walk_ui_expr(value, scopes);
                if let Some(scope) = scopes.last_mut() {
                    for name in names {
                        scope.insert(name.text.clone(), None);
                    }
                }
            }
            Stmt::LetList { name, init, .. } => {
                if let Some(init) = init {
                    self.walk_ui_expr(init, scopes);
                }
                if let Some(scope) = scopes.last_mut() {
                    scope.insert(name.text.clone(), None);
                }
            }
            Stmt::Assign {
                place, op, value, ..
            } => {
                self.walk_ui_expr(value, scopes);
                match place.parts.as_slice() {
                    [name] => {
                        let origin = if *op == AssignOp::Set {
                            self.ui_origin_of_expr(value, scopes)
                        } else {
                            None
                        };
                        Self::ui_assign_var(scopes, &name.text, origin);
                    }
                    [object, property] => {
                        if *op != AssignOp::Set {
                            return;
                        }
                        let Some(origin) = Self::ui_origin_of_var(scopes, &object.text) else {
                            return;
                        };
                        self.ui_check_property_trap(origin, &property.text, place.span);
                        if property.text == "position" {
                            if let Expr::Tuple { items, span } = value {
                                self.ui_check_fixed_position(items, *span);
                            }
                        }
                    }
                    _ => {}
                }
            }
            Stmt::SetIndex { index, value, .. } => {
                self.walk_ui_expr(index, scopes);
                self.walk_ui_expr(value, scopes);
            }
            Stmt::Call(call) => self.walk_ui_call(call, scopes),
            Stmt::If {
                cond,
                then,
                otherwise,
                ..
            } => {
                self.walk_ui_expr(cond, scopes);
                let base = scopes.clone();
                let mut then_scopes = base.clone();
                self.walk_ui_block(then, &mut then_scopes);
                let mut written = BTreeSet::new();
                Self::ui_collect_assigns(then, &mut written);
                if let Some(otherwise) = otherwise {
                    let mut else_scopes = base;
                    self.walk_ui_block(otherwise, &mut else_scopes);
                    Self::ui_collect_assigns(otherwise, &mut written);
                }
                for name in written {
                    Self::ui_assign_var(scopes, &name, None);
                }
            }
            Stmt::For {
                var,
                iter,
                filter,
                body,
                ..
            } => {
                self.walk_ui_expr(iter, scopes);
                if let Some(filter) = filter {
                    self.walk_ui_expr(filter, scopes);
                }
                let mut inner = scopes.clone();
                inner.push(BTreeMap::new());
                if let Some(scope) = inner.last_mut() {
                    scope.insert(var.text.clone(), None);
                }
                self.walk_ui_block(body, &mut inner);
                let mut written = BTreeSet::new();
                Self::ui_collect_assigns(body, &mut written);
                for name in written {
                    Self::ui_assign_var(scopes, &name, None);
                }
            }
            Stmt::While {
                cond, max, body, ..
            } => {
                self.walk_ui_expr(cond, scopes);
                if let Some(max) = max {
                    self.walk_ui_expr(max, scopes);
                }
                let mut inner = scopes.clone();
                self.walk_ui_block(body, &mut inner);
                let mut written = BTreeSet::new();
                Self::ui_collect_assigns(body, &mut written);
                for name in written {
                    Self::ui_assign_var(scopes, &name, None);
                }
            }
            Stmt::Attempt { arms, .. } => {
                let base = scopes.clone();
                let mut written = BTreeSet::new();
                for arm in arms {
                    let mut inner = base.clone();
                    self.walk_ui_block(arm, &mut inner);
                    Self::ui_collect_assigns(arm, &mut written);
                }
                for name in written {
                    Self::ui_assign_var(scopes, &name, None);
                }
            }
            Stmt::Return { value, .. } => {
                if let Some(value) = value {
                    self.walk_ui_expr(value, scopes);
                }
            }
            Stmt::After {
                delay, body, ..
            } => {
                self.walk_ui_expr(delay, scopes);
                let mut inner = scopes.clone();
                self.walk_ui_block(body, &mut inner);
            }
            Stmt::Wait { what, .. } => match what {
                AstWait::Time(expr) | AstWait::Until(expr) => self.walk_ui_expr(expr, scopes),
                AstWait::On { call, when } => {
                    if let Some(when) = when {
                        self.walk_ui_expr(when, scopes);
                    }
                    self.walk_ui_call(call, scopes);
                }
            },
            Stmt::Start { call, .. } | Stmt::Emit { call, .. } => self.walk_ui_call(call, scopes),
            Stmt::Require { cond, .. } => self.walk_ui_expr(cond, scopes),
            Stmt::Break { .. }
            | Stmt::Continue { .. }
            | Stmt::Cancel { .. }
            | Stmt::Ms { .. } => {}
        }
    }

    fn walk_ui_expr(&mut self, expr: &Expr, scopes: &mut UiScopes) {
        match expr {
            Expr::Text { parts, .. } => {
                for part in parts {
                    if let TextPart::Expr(inner) = part {
                        self.walk_ui_expr(inner, scopes);
                    }
                }
            }
            Expr::Tuple { items, .. } => {
                for item in items {
                    self.walk_ui_expr(item, scopes);
                }
            }
            Expr::Record { fields, .. } => {
                for (_, value) in fields {
                    self.walk_ui_expr(value, scopes);
                }
            }
            Expr::Call(call) => self.walk_ui_call(call, scopes),
            Expr::Index { index, .. } => self.walk_ui_expr(index, scopes),
            Expr::Unary { expr, .. } => self.walk_ui_expr(expr, scopes),
            Expr::Binary { left, right, .. } => {
                self.walk_ui_expr(left, scopes);
                self.walk_ui_expr(right, scopes);
            }
            Expr::Aggregate {
                value,
                iter,
                filter,
                ..
            } => {
                if let Some(value) = value {
                    self.walk_ui_expr(value, scopes);
                }
                self.walk_ui_expr(iter, scopes);
                if let Some(filter) = filter {
                    self.walk_ui_expr(filter, scopes);
                }
            }
            Expr::Start { call, .. } | Expr::Wait { call, .. } => self.walk_ui_call(call, scopes),
            Expr::After { delay, body, .. } => {
                self.walk_ui_expr(delay, scopes);
                let mut inner = scopes.clone();
                self.walk_ui_block(body, &mut inner);
            }
            Expr::Number { .. }
            | Expr::Percent { .. }
            | Expr::Rate { .. }
            | Expr::Duration { .. }
            | Expr::Color { .. }
            | Expr::Bool { .. }
            | Expr::Path(_) => {}
        }
    }

    fn walk_ui_call(&mut self, call: &Call, scopes: &mut UiScopes) {
        // `image_button` (`create_image_button_overlay`) with the white-plane mesh: invisible (O6).
        if self.ui_call_is_kit_image_button(call, scopes) && self.ui_call_has_white_plane(call, scopes) {
            self.push_ui_warning(
                call.span,
                "`image_button` (`create_image_button_overlay`) with `mesh.white_plane` never became visible in \
                 Warband 1.174\n\
                 help: give `image_button` a real picture mesh for the normal and pressed states instead of \
                 `mesh.white_plane`; the white plane is for the coloured `mesh`/`ui.panel` rectangle. \
                 Evidence: UI_KALIBRASYON O6 image_button — sizes (1,1), (5,3) and (12,6) were invisible; \
                 deney 8 and deney 9's white-plane button were invisible too",
            );
        }
        // `o.animate_to_position(ms, (x, y))` on an overlay: fixed off-screen coordinates.
        if let [receiver, method] = call.callee.parts.as_slice() {
            if method.text == "animate_to_position"
                && Self::ui_origin_of_var(scopes, &receiver.text).is_some()
            {
                for arg in call.args.iter().skip(1) {
                    if let Expr::Tuple { items, span } = arg {
                        self.ui_check_fixed_position(items, *span);
                    }
                }
            }
        }
        for arg in &call.args {
            self.walk_ui_expr(arg, scopes);
        }
    }

    fn ui_call_is_kit_image_button(&self, call: &Call, scopes: &UiScopes) -> bool {
        let parts: Vec<String> = call.callee.parts.iter().map(|part| part.text.clone()).collect();
        if parts.first().is_some_and(|head| Self::ui_var_declared(scopes, head)) {
            return false;
        }
        parts.as_slice() == ["ui", "image_button"] && self.user_fn(&parts).is_none()
    }

    fn ui_call_has_white_plane(&self, call: &Call, scopes: &UiScopes) -> bool {
        let mesh_shadowed = Self::ui_var_declared(scopes, "mesh");
        call.args.iter().take(2).any(|arg| match arg {
            Expr::Path(path) => {
                !mesh_shadowed
                    && path.parts.len() == 2
                    && path.parts[0].text == "mesh"
                    && path.parts[1].text == "white_plane"
            }
            _ => false,
        })
    }

    fn ui_origin_of_expr(&self, expr: &Expr, scopes: &UiScopes) -> Option<UiOrigin> {
        match expr {
            Expr::Path(path) if path.parts.len() == 1 => {
                Self::ui_origin_of_var(scopes, &path.parts[0].text)
            }
            Expr::Call(call) | Expr::Wait { call, .. } => self.ui_origin_of_call(call, scopes),
            _ => None,
        }
    }

    fn ui_origin_of_call(&self, call: &Call, scopes: &UiScopes) -> Option<UiOrigin> {
        let parts: Vec<String> = call.callee.parts.iter().map(|part| part.text.clone()).collect();
        if parts.first().is_some_and(|head| Self::ui_var_declared(scopes, head)) {
            return None;
        }
        if let Some((script, _, _)) = self.user_fn(&parts) {
            match script.as_str() {
                "script_uw_ui_game_button_at" => return Some(UiOrigin::GameButton),
                "script_uw_ui_number_box_at" => return Some(UiOrigin::NumberBox),
                "script_uw_ui_listbox_at" | "script_uw_ui_listbox_wh" | "script_uw_ui_list_view" => {
                    return Some(UiOrigin::Listbox)
                }
                "script_uw_ui_image_button_at" => return Some(UiOrigin::ImageButton),
                _ => {}
            }
        } else if let [head, name] = parts.as_slice() {
            if head == "ui" {
                match name.as_str() {
                    "game_button" => return Some(UiOrigin::GameButton),
                    "number_box" => return Some(UiOrigin::NumberBox),
                    "listbox" => return Some(UiOrigin::Listbox),
                    "image_button" => return Some(UiOrigin::ImageButton),
                    _ => {}
                }
            }
        }
        (self.call_kind(call).as_deref() == Some("ui")).then_some(UiOrigin::OtherUi)
    }

    fn ui_check_property_trap(&mut self, origin: UiOrigin, property: &str, span: Span) {
        let message = match (origin, property) {
            (UiOrigin::GameButton, "size") => "`size` on a `game_button` overlay: `overlay_set_size` does not \
                 work on `create_game_button_overlay` — it draws the button backwards and oversized\n\
                 help: do not write `size` on a `game_button`; leave its natural size (`ui.game_button_at` \
                 writes no size). Evidence: UI_KALIBRASYON O3 game_button — sizes 0.5, 1 and 2 each drew a \
                 screen-sized image with the label upside down"
                .to_owned(),
            (UiOrigin::NumberBox, "size" | "color" | "alpha") => format!(
                "`{property}` on a `number_box` overlay is ignored in Warband 1.174 (no visible effect)\n\
                 help: remove `{property}` from the `number_box`; its box keeps the built-in size and \
                 colours. Evidence: UI_KALIBRASYON O10 number_box — size 0.5, 1 and 2 drew the same box, \
                 and color and alpha were ineffective"
            ),
            (UiOrigin::Listbox, "size" | "color" | "alpha") => format!(
                "`{property}` on a `listbox` overlay is ignored in Warband 1.174 (no visible effect)\n\
                 help: remove `{property}` from the `listbox`; its size, colour and alpha stay the engine's \
                 own. Evidence: UI_KALIBRASYON O15 listbox — size was ineffective (0.5, 1 and 2, and the \
                 add_item order, made no difference), color and alpha were ineffective, and the box stayed a \
                 plain black rectangle (deney 2)"
            ),
            _ => return,
        };
        self.push_ui_warning(span, &message);
    }

    fn ui_check_fixed_position(&mut self, items: &[Expr], span: Span) {
        let literal = |expr: Option<&Expr>| match expr {
            Some(Expr::Number { milli, .. }) => Some(*milli),
            _ => None,
        };
        if let Some(x) = literal(items.first()) {
            if x > 1_000 {
                let shown = ui_milli_text(x);
                let message = format!(
                    "fixed overlay position x = {shown} is past the right edge of the screen (x runs 0..1 = \
                     0..1000 units)\n\
                     help: keep a fixed overlay x at or below 1. Evidence: UI_KALIBRASYON §1 Ekran koordinatı \
                     — x 0..1000 units = the whole screen width (UW unit 0..1); §4 kural 5 (y's upper bound 0.75)"
                );
                self.push_ui_warning(span, &message);
            }
        }
        if let Some(y) = literal(items.get(1)) {
            if y > 750 {
                let shown = ui_milli_text(y);
                let message = format!(
                    "fixed overlay position y = {shown} is above the top edge of the screen (y runs 0..0.75 = \
                     0..750 units, 0 at the bottom)\n\
                     help: keep a fixed overlay y at or below 0.75. Evidence: UI_KALIBRASYON §1 Ekran \
                     koordinatı — y 0..750 units, 0 at the bottom (UW unit 0..0.75); §4 kural 5 (y's upper \
                     bound 0.75)"
                );
                self.push_ui_warning(span, &message);
            }
        }
    }

    fn ui_origin_of_var(scopes: &UiScopes, name: &str) -> Option<UiOrigin> {
        scopes.iter().rev().find_map(|scope| scope.get(name)).copied().flatten()
    }

    fn ui_var_declared(scopes: &UiScopes, name: &str) -> bool {
        scopes.iter().any(|scope| scope.contains_key(name))
    }

    fn ui_assign_var(scopes: &mut UiScopes, name: &str, origin: Option<UiOrigin>) {
        if let Some(scope) = scopes.iter_mut().rev().find(|scope| scope.contains_key(name)) {
            scope.insert(name.to_owned(), origin);
        }
    }

    /// Single-name assignments anywhere in `body` (nested blocks included): outer locals they
    /// touch are forgotten after a branch or loop, so unknown control flow never warns falsely.
    fn ui_collect_assigns(body: &Block, out: &mut BTreeSet<String>) {
        for stmt in body {
            match stmt {
                Stmt::Assign { place, .. } if place.parts.len() == 1 => {
                    out.insert(place.parts[0].text.clone());
                }
                Stmt::If { then, otherwise, .. } => {
                    Self::ui_collect_assigns(then, out);
                    if let Some(otherwise) = otherwise {
                        Self::ui_collect_assigns(otherwise, out);
                    }
                }
                Stmt::For { body, .. }
                | Stmt::While { body, .. }
                | Stmt::After { body, .. } => Self::ui_collect_assigns(body, out),
                Stmt::Attempt { arms, .. } => {
                    for arm in arms {
                        Self::ui_collect_assigns(arm, out);
                    }
                }
                _ => {}
            }
        }
    }
}

/// A UW number in thousandths as shown text (`1200` → `1.2`, `800` → `0.8`).
fn ui_milli_text(milli: i64) -> String {
    let whole = milli / 1_000;
    let frac = (milli % 1_000).abs();
    if frac == 0 {
        format!("{whole}")
    } else {
        let digits = format!("{frac:03}");
        format!("{whole}.{}", digits.trim_end_matches('0'))
    }
}

#[cfg(test)]
mod tests {
    use crate::lower::{lower, CoreData};
    use crate::{Arg, Lowered};

    fn kit_atlas() -> uw_atlas::Atlas {
        uw_atlas::Atlas::from_path(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/atlas_kit.json"))
            .expect("atlas_kit fixture")
    }

    fn lower_kit(source: &str) -> Lowered {
        let file = crate::parse("c", "features/c.uw", source).expect("parses");
        let data = CoreData::builtin().expect("builtin CoreData");
        lower(&[file], &kit_atlas(), &data).unwrap_or_else(|e| panic!("lower failed: {e:?}"))
    }

    #[test]
    fn std_keep_alive_restarts_a_plain_screen_from_every_frame() {
        let source = "screen hud {\n  on load {\n    let a = 1\n  }\n}\nscreen calc {\n  on load {\n    let b = 2\n  }\n}\n\
                      every frame {\n  ui.keep_alive(hud)\n}\n";
        let lowered = lower_kit(source);
        let keep_alive = &lowered
            .scripts
            .iter()
            .find(|(name, _)| name == "uw_ui_keep_alive")
            .expect("used std keep_alive is built")
            .1;
        let guard = keep_alive
            .iter()
            .find(|op| op.name == "is_presentation_active")
            .expect("keep_alive asks whether the screen is up");
        assert!(guard.neg, "{keep_alive:?}");
        assert_eq!(guard.args, [Arg::Local(":p".to_owned())], "{keep_alive:?}");
        let start = keep_alive
            .iter()
            .find(|op| op.name == "start_presentation")
            .expect("keep_alive starts the screen");
        assert_eq!(start.args, [Arg::Local(":p".to_owned())], "{keep_alive:?}");
        let frame = &lowered
            .scripts
            .iter()
            .find(|(name, _)| name == "uw_mission_frame")
            .expect("mission frame")
            .1;
        assert!(
            frame.iter().any(|op| op.name == "call_script"
                && op.args == [Arg::Name("script_uw_ui_keep_alive".to_owned()), Arg::Name("prsnt_uw_c_hud".to_owned())]),
            "every frame keeps the hud screen up: {frame:?}"
        );
    }

    #[test]
    fn screen_map_inside_a_screen_warns_and_names_the_native_way_out() {
        let source = "screen board {\n  on event_state_change(o) {\n    presentation.duration = 0\n    screen.map()\n  }\n}\n";
        let lowered = lower_kit(source);
        let map = &lowered.presentations[0].others[0].1;
        assert!(
            map.iter().any(|op| op.name == "change_screen_map"),
            "the kit word is still lowered as written: {map:?}"
        );
        assert!(
            map.iter().any(|op| op.name == "presentation_set_duration" && op.args == [Arg::Int(0)]),
            "{map:?}"
        );
        let warnings: Vec<_> = lowered
            .warnings
            .iter()
            .filter(|w| w.message.contains("`screen.map()` inside a screen"))
            .collect();
        assert_eq!(warnings.len(), 1, "{:?}", lowered.warnings);
        let warning = warnings[0];
        assert_eq!(warning.line, 4);
        assert!(warning.span.is_some());
        assert!(warning.message.contains("screen.return()"), "{warning}");
        assert!(warning.message.contains("prsnt_retirement"), "{warning}");
        assert!(warning.message.contains("on enter"), "{warning}");
    }

    #[test]
    fn screen_return_inside_a_screen_is_the_native_way_out_and_does_not_warn() {
        let source = "screen board {\n  on event_state_change(o) {\n    presentation.duration = 0\n    screen.return()\n  }\n}\n";
        let lowered = lower_kit(source);
        let event = &lowered.presentations[0].others[0].1;
        assert!(
            event.iter().any(|op| op.name == "change_screen_return"),
            "screen.return() is change_screen_return: {event:?}"
        );
        assert!(
            lowered.warnings.iter().all(|w| !w.message.contains("inside a screen")),
            "{:?}",
            lowered.warnings
        );
    }

    #[test]
    fn start_background_inside_a_menu_warns_and_suggests_start() {
        let source = "screen panel {\n  on load {\n    let a = 1\n  }\n}\n\
                      menu hub {\n  text = \"Hub\"\n  option show \"Show\" {\n    panel.start_background()\n  }\n}\n";
        let lowered = lower_kit(source);
        let option = &lowered.menus[0].options[0];
        assert!(
            option
                .consequence
                .iter()
                .any(|op| op.name == "start_background_presentation"),
            "the kit word is still lowered as written: {:?}",
            option.consequence
        );
        let warnings: Vec<_> = lowered
            .warnings
            .iter()
            .filter(|w| w.message.contains("start_background_presentation"))
            .collect();
        assert_eq!(warnings.len(), 1, "{:?}", lowered.warnings);
        let warning = warnings[0];
        assert_eq!(warning.line, 9);
        assert!(warning.span.is_some());
        assert!(warning.message.contains("not a reliable way to show a screen from a menu"), "{warning}");
        assert!(warning.message.contains("`.start()` (`start_presentation`)"), "{warning}");
        assert!(warning.message.contains("presentation.duration = 0"), "{warning}");
        assert!(warning.message.contains("deney 14/14B"), "{warning}");
        assert!(warning.message.contains("hiç görünmedi"), "{warning}");
    }

    #[test]
    fn start_background_outside_a_menu_warns_that_it_is_menu_only() {
        let source = "screen panel {\n  on load {\n    let a = 1\n  }\n}\n\
                      fn show() {\n  panel.start_background()\n}\n";
        let lowered = lower_kit(source);
        let warnings: Vec<_> = lowered
            .warnings
            .iter()
            .filter(|w| w.message.contains("start_background_presentation"))
            .collect();
        assert_eq!(warnings.len(), 1, "{:?}", lowered.warnings);
        let warning = warnings[0];
        assert_eq!(warning.line, 7);
        assert!(warning.message.contains("can only be used in game menus"), "{warning}");
        assert!(warning.message.contains("`.start()` (`start_presentation`)"), "{warning}");
        assert!(warning.message.contains("deney 14/14B"), "{warning}");
        assert!(warning.message.contains("hiç görünmedi"), "{warning}");
    }

    #[test]
    fn a_menu_enter_block_is_menu_context_and_may_map_out() {
        let source = "on menu.camp.enter {\n  screen.map()\n}\n";
        let lowered = lower_kit(source);
        let appended: Vec<_> = lowered
            .menu_appends
            .iter()
            .flat_map(|(_, ops)| ops.iter())
            .filter(|op| op.name == "change_screen_map")
            .collect();
        assert_eq!(appended.len(), 1, "{:?}", lowered.menu_appends);
        assert!(
            lowered.warnings.iter().all(|w| !w.message.contains("`screen.map()` inside a screen")),
            "a menu enter block is not a presentation: {:?}",
            lowered.warnings
        );
    }

    #[test]
    fn std_keep_alive_is_left_out_when_nobody_calls_it() {
        let lowered = lower_kit("screen hud {\n  on load {\n    let a = 1\n  }\n}\n");
        assert!(
            !lowered.scripts.iter().any(|(name, _)| name == "uw_ui_keep_alive"),
            "an unused std function is not built"
        );
    }

    fn ui_warnings_containing<'a>(lowered: &'a Lowered, needle: &str) -> Vec<&'a crate::Error> {
        lowered
            .warnings
            .iter()
            .filter(|warning| warning.message.contains(needle))
            .collect()
    }

    #[test]
    fn game_button_size_warns_with_o3_evidence_and_keeps_output() {
        let source = "screen s {\n  on load {\n    let g = ui.game_button(\"Go\")\n    \
                      g.size = (0.5, 0.5)\n    g.color = #FFFFFF\n    g.alpha = 200\n    \
                      let ig = ui.in_game_button(\"Close\")\n    ig.size = (1.0, 1.0)\n    \
                      let alias = g\n    alias.size = (2.0, 2.0)\n  }\n}\n";
        let lowered = lower_kit(source);
        let warnings = ui_warnings_containing(&lowered, "`game_button` overlay");
        assert_eq!(warnings.len(), 2, "{:?}", lowered.warnings);
        assert_eq!(warnings[0].line, 4);
        assert_eq!(warnings[1].line, 10);
        for warning in &warnings {
            assert!(warning.span.is_some());
            assert!(warning.message.contains("UI_KALIBRASYON O3 game_button"), "{warning}");
            assert!(warning.message.contains("backwards"), "{warning}");
        }
        let ops = &lowered.presentations[0].on_load;
        assert!(ops.iter().any(|op| op.name == "create_game_button_overlay"));
        assert!(ops.iter().any(|op| op.name == "overlay_set_size"), "the kit word is still emitted as written");
    }

    #[test]
    fn number_box_and_listbox_ignored_properties_warn_o10_and_o15() {
        let source = "screen s {\n  on load {\n    let n = ui.number_box(0, 10)\n    \
                      n.size = (2.0, 2.0)\n    n.color = #FF0000\n    n.alpha = 128\n    n.val = 5\n    \
                      let l = ui.listbox(\" \", 0)\n    l.size = (1.0, 1.0)\n    l.color = #00FF00\n    \
                      l.alpha = 64\n    l.add_item(\"x\")\n    l.position = (0.1, 0.1)\n  }\n}\n";
        let lowered = lower_kit(source);
        let boxes = ui_warnings_containing(&lowered, "`number_box` overlay");
        assert_eq!(boxes.len(), 3, "{:?}", lowered.warnings);
        assert_eq!(boxes.iter().map(|w| w.line).collect::<Vec<_>>(), vec![4, 5, 6]);
        for warning in &boxes {
            assert!(warning.message.contains("UI_KALIBRASYON O10 number_box"), "{warning}");
        }
        let lists = ui_warnings_containing(&lowered, "`listbox` overlay");
        assert_eq!(lists.len(), 3, "{:?}", lowered.warnings);
        assert_eq!(lists.iter().map(|w| w.line).collect::<Vec<_>>(), vec![9, 10, 11]);
        for warning in &lists {
            assert!(warning.message.contains("UI_KALIBRASYON O15 listbox"), "{warning}");
        }
        assert!(lowered.warnings.iter().all(|w| ![7, 12, 13].contains(&w.line)), "{:?}", lowered.warnings);
    }

    #[test]
    fn image_button_with_white_plane_warns_o6_and_real_meshes_do_not() {
        let source = "screen s {\n  on load {\n    \
                      let a = ui.image_button(mesh.white_plane, mesh.pic_camp)\n    \
                      let b = ui.image_button(mesh.pic_camp, mesh.white_plane)\n    \
                      let c = ui.image_button(mesh.pic_camp, mesh.pic_camp)\n    \
                      let d = ui.image_button(mesh.white_plane, mesh.white_plane)\n    \
                      let plain = ui.mesh(mesh.white_plane)\n  }\n}\n";
        let lowered = lower_kit(source);
        let warnings = ui_warnings_containing(&lowered, "`mesh.white_plane` never became visible");
        assert_eq!(warnings.len(), 3, "{:?}", lowered.warnings);
        assert_eq!(warnings.iter().map(|w| w.line).collect::<Vec<_>>(), vec![3, 4, 6]);
        for warning in &warnings {
            assert!(warning.message.contains("UI_KALIBRASYON O6 image_button"), "{warning}");
            assert!(warning.message.contains("deney 8 and deney 9"), "{warning}");
        }
        let creates = lowered.presentations[0]
            .on_load
            .iter()
            .filter(|op| op.name == "create_image_button_overlay")
            .count();
        assert_eq!(creates, 4, "warning only: every image button is still lowered");
    }

    #[test]
    fn fixed_overlay_position_past_bounds_warns_and_variables_and_boundaries_do_not() {
        let source = "const TOP = 1.1\nscreen s {\n  on load {\n    let t = ui.text(\"x\")\n    \
                      t.position = (1.2, 0.2)\n    t.position = (0.5, 0.8)\n    t.position = (1.2, 0.8)\n    \
                      t.position = (1.0, 0.75)\n    let vx = 1.5\n    let vy = 0.9\n    \
                      t.position = (vx, vy)\n    t.position = (vx + 0.1, vy * 2)\n    \
                      t.position = (TOP, TOP)\n    let m = ui.mesh(mesh.white_plane)\n    \
                      m.position = (1.5, 0.9)\n    t.animate_to_position(100, (0.2, 0.9))\n    \
                      t.animate_to_position(100, (vx, vy))\n    t.position = (2, 0.1)\n    \
                      t.position = (0.1, 1)\n  }\n}\n";
        let lowered = lower_kit(source);
        let warnings = ui_warnings_containing(&lowered, "fixed overlay position");
        assert_eq!(warnings.len(), 9, "{:?}", lowered.warnings);
        let lines: Vec<u32> = warnings.iter().map(|w| w.line).collect();
        assert_eq!(lines, vec![5, 6, 7, 7, 15, 15, 16, 18, 19], "{:?}", lowered.warnings);
        assert!(warnings.iter().all(|w| w.message.contains("UI_KALIBRASYON §1 Ekran koordinatı")));
        assert!(warnings.iter().all(|w| w.message.contains("§4 kural 5")));
        assert!(warnings.iter().any(|w| w.message.contains("x = 1.2")), "{:?}", lowered.warnings);
        assert!(warnings.iter().any(|w| w.message.contains("y = 0.8")), "{:?}", lowered.warnings);
        assert!(warnings.iter().any(|w| w.message.contains("x = 2")), "{:?}", lowered.warnings);
        assert!(
            lowered.warnings.iter().all(|w| ![8, 11, 12, 13, 17].contains(&w.line)),
            "boundary, variables, expressions and a named constant do not warn: {:?}",
            lowered.warnings
        );
    }

    #[test]
    fn ui_warnings_track_std_ui_helpers_and_avoid_out_of_scope_types() {
        let source = "screen s {\n  on load {\n    let g = ui.game_button_at(\"Go\", 0.1, 0.2)\n    \
                      g.size = (0.5, 0.5)\n    let n = ui.number_box_at(0, 10, 0.1, 0.2)\n    \
                      n.color = #FFFFFF\n    let l = ui.listbox_at(0.1, 0.1)\n    l.alpha = 96\n    \
                      let lv = ui.list_view(0.1, 0.1)\n    lv.size = (0.6, 0.6)\n    \
                      g.color = #FFFFFF\n    n.val = 5\n    l.add_item(\"x\")\n    lv.add_item(\"y\")\n  }\n}\n";
        let lowered = lower_kit(source);
        assert_eq!(ui_warnings_containing(&lowered, "`game_button` overlay").len(), 1, "{:?}", lowered.warnings);
        assert_eq!(ui_warnings_containing(&lowered, "`number_box` overlay").len(), 1, "{:?}", lowered.warnings);
        assert_eq!(ui_warnings_containing(&lowered, "`listbox` overlay").len(), 2, "{:?}", lowered.warnings);
        assert!(lowered.warnings.iter().all(|w| w.file != "std/ui.uw"), "{:?}", lowered.warnings);
    }

    #[test]
    fn clean_ui_code_produces_no_warnings() {
        let source = "screen clean {\n  on load {\n    let t = ui.text(\"ok\")\n    \
                      t.position = (1.0, 0.75)\n    let g = ui.game_button(\"Go\")\n    \
                      g.color = #FFFFFF\n    g.position = (0.2, 0.2)\n    let n = ui.number_box(0, 10)\n    \
                      n.val = 5\n    n.position = (0.1, 0.1)\n    let l = ui.listbox(\" \", 0)\n    \
                      l.add_item(\"A\")\n    l.val = 0\n    let img = ui.image_button(mesh.pic_camp, mesh.pic_camp)\n    \
                      img.size = (1.0, 1.0)\n    img.color = #FFFFFF\n    let m = ui.mesh(mesh.white_plane)\n    \
                      m.size = (2.0, 2.0)\n    m.position = (0.5, 0.5)\n    let ig = ui.in_game_button(\"Close\")\n    \
                      ig.size = (1.0, 1.0)\n  }\n}\n";
        let lowered = lower_kit(source);
        assert!(lowered.warnings.is_empty(), "{:?}", lowered.warnings);
    }

    #[test]
    fn ui_warnings_do_not_leak_across_branches_or_reassignments() {
        let source = "screen s {\n  on load {\n    let g = ui.game_button(\"A\")\n    \
                      if true {\n      g = ui.text(\"plain\")\n    }\n    g.size = (0.5, 0.5)\n    \
                      let n = ui.number_box(0, 10)\n    n = ui.text(\"plain\")\n    n.color = #FFFFFF\n    \
                      if true {\n      let g = ui.text(\"inner\")\n      g.size = (2.0, 2.0)\n    }\n  }\n}\n";
        let lowered = lower_kit(source);
        let warnings = ui_warnings_containing(&lowered, "`game_button` overlay");
        assert!(warnings.is_empty(), "{:?}", lowered.warnings);
        let warnings = ui_warnings_containing(&lowered, "`number_box` overlay");
        assert!(warnings.is_empty(), "{:?}", lowered.warnings);
    }
}

//! Events of the modder's own (DIL_V1 §10, ROADMAP D5): `event quest_done(q: number)`, raised with `emit
//! quest_done(3)`, heard with `on quest_done(q) when q == 3 { … }`.
//!
//! An event `e` of module `M` becomes `script_uw_M_e`, which takes the event's values like a `fn` takes its
//! parameters and calls its listeners one after the other, in the order of the files and then of the lines. `emit`
//! is a call of that script. Every listener is a script of its own (`script_uwon_M_e_<n>`; the prefix keeps it apart
//! from every written name) with its `when` and body inside one `try_begin … try_end`: a condition that fails in a
//! script's outermost block fails the caller's block too, so without it one listener would stop the next one and the
//! code that raised the event.
//!
//! The listeners run inside the `emit`, so an event raised again from its own listener would never end: the call
//! graph is checked once everything is built (E-M1-08).

use std::collections::VecDeque;

use serde::Deserialize;

use super::declare::{engine_params, fid_for_flow};
use super::*;

/// The kit's meaning notes on every `ti_*` hook (`kit-meta/anlam/kancalar/ti.json`): the
/// parameter channels and kinds of a scene-prop trigger. Never guessed: a scene-prop event
/// binds as many trigger parameters as the kit's own notes give it, in their kinds.
const TI_HOOKS_JSON: &str = include_str!("../../../../kit-meta/anlam/kancalar/ti.json");

#[derive(Debug, Deserialize)]
struct TiHookEntry {
    #[serde(default)]
    params: Vec<TiHookParam>,
}

#[derive(Debug, Deserialize)]
struct TiHookParam {
    #[serde(default)]
    kanal: String,
    #[serde(default)]
    tur: String,
}

/// The UW kinds of a kit `ti_*` hook's parameters in channel order (`trigger_param_1`, `2`, …),
/// from `kit-meta/anlam/kancalar/ti.json`. `None` when the kit notes do not name the hook.
/// A kit `scene_prop` value is the UW `prop` object kind; `player` is the UW `agent` object.
fn kit_hook_param_kinds(constant: &str) -> Option<Vec<Option<String>>> {
    use std::collections::HashMap;
    use std::sync::OnceLock;
    static MAP: OnceLock<HashMap<String, Vec<Option<String>>>> = OnceLock::new();
    let map = MAP.get_or_init(|| {
        let entries: HashMap<String, TiHookEntry> =
            serde_json::from_str(TI_HOOKS_JSON).unwrap_or_default();
        entries
            .into_iter()
            .map(|(name, entry)| {
                let mut params: Vec<(usize, String)> = entry
                    .params
                    .into_iter()
                    .enumerate()
                    .map(|(index, param)| {
                        let channel = param
                            .kanal
                            .strip_prefix("trigger_param_")
                            .and_then(|n| n.parse::<usize>().ok())
                            .unwrap_or(index + 1);
                        let kind = match param.tur.as_str() {
                            "scene_prop" => "prop".to_owned(),
                            "player" => "agent".to_owned(),
                            other => other.to_owned(),
                        };
                        (channel, kind)
                    })
                    .collect();
                params.sort_by_key(|(channel, _)| *channel);
                let kinds = params
                    .into_iter()
                    .enumerate()
                    .map(|(index, (channel, kind))| {
                        // only a contiguous trigger_param_1.. sequence is a usable signature
                        (channel == index + 1 && !kind.is_empty()).then_some(kind)
                    })
                    .collect();
                (name, kinds)
            })
            .collect()
    });
    map.get(constant).cloned()
}

/// A declared event and who hears it.
#[derive(Debug, Clone)]
pub(super) struct EventInfo {
    params: Vec<Ident>,
    kinds: Vec<Option<Ident>>,
    /// Where it is declared: its file as shown and its line.
    path: String,
    line: u32,
    /// The listener scripts in the order they run, each with the feature it is written in.
    listeners: Vec<(String, String)>,
}

/// `on` names an event of the engine: these forms are the engine's even when a file of the mod is called `game`.
pub(super) fn is_engine_event(event: &Path) -> bool {
    let parts: Vec<&str> = event.parts.iter().map(|part| part.text.as_str()).collect();
    matches!(
        parts.as_slice(),
        // `scene_prop.<prop>.<trigger>` is handled by `listener_item_max` in this module (K-OLAY-PARAM:
        // one or more trigger parameters from the kit's notes); the planner's engine waits still catch
        // it in `engine_wait_target` before asking this.
        ["mission", _] | ["game", _] | ["key", "pressed" | "released"] | ["menu", _, "enter"] | ["item", _, _] | ["map_icon", _, _] | ["simple_trigger", _]
    )
}

/// The first name written twice in a list of values.
fn repeated(names: &[Ident]) -> Option<&Ident> {
    names.iter().enumerate().find(|(index, name)| names[..*index].iter().any(|n| n.text == name.text)).map(|(_, name)| name)
}

impl Ctx<'_> {
    /// Registers every `event`, after the functions (an event and a function of one file share the name's script).
    pub(super) fn declare_events(&mut self, files: &[File], errors: &mut Vec<Error>) {
        for file in files {
            self.enter(file);
            for item in &file.items {
                let Item::Event { name, params, param_kinds, span } = item else { continue };
                if let Err(error) = self.declare_event(name, params, param_kinds, *span) {
                    errors.push(error);
                }
            }
        }
    }

    fn declare_event(&mut self, name: &Ident, params: &[Ident], kinds: &[Option<Ident>], span: Span) -> Result<(), Error> {
        let key = (self.feature.clone(), name.text.clone());
        if let Some(old) = self.events.get(&key) {
            let message = format!("event '{}' is declared twice (the first one is on line {})", name.text, old.line);
            return Err(self.error(name.span, &message));
        }
        if self.fns.contains_key(&key) {
            return Err(self.error(
                name.span,
                &format!("'{}' is already a function of this file: give the event another name", name.text),
            ));
        }
        // known even when a value below has an error, so its `emit`s and listeners give no second one
        self.events.insert(
            key.clone(),
            EventInfo {
                params: params.to_vec(),
                kinds: kinds.to_vec(),
                path: self.path.clone(),
                line: span.line,
                listeners: Vec::new(),
            },
        );
        // an `emit` is checked and lowered like a call of a function with these parameters
        self.fn_params.insert(key, FnParams::new(params, kinds, &vec![None; params.len()]));
        if let Some(twice) = repeated(params) {
            return Err(self.error(twice.span, &format!("event '{}' has two values called '{}'", name.text, twice.text)));
        }
        for kind in kinds.iter().flatten() {
            if kind.text == "text" {
                return Err(self.error(
                    kind.span,
                    "an event cannot carry a text: texts travel in shared string registers, and the first listener \
                     may overwrite them before the next one reads\n  \
                     keep the text in a `var` (`var line: text`) that the listeners read, or pass a number and pick \
                     the text in the listener",
                ));
            }
            if let Some(message) = self.param_type_problem(&kind.text) {
                return Err(self.error(kind.span, &message));
            }
        }
        let count = engine_params(params, kinds);
        if count > 15 {
            return Err(self.error(
                span,
                &format!(
                    "event '{}' has {count} values (a list counts 3, a pos 4); the engine allows at most 15",
                    name.text
                ),
            ));
        }
        Ok(())
    }

    /// The (feature, name) of the event `parts` names (`quest_done`, `mill.quest_done`), if it names one.
    /// The engine waits (D5k-a) name their synthetic event too: `game.<hook>` by the hook's canonical bare
    /// name (so `game.Character_Screen_Requested` finds the one `game.character_screen_requested` wait
    /// declared, as its forwarding script is `game_character_screen_requested`),
    /// `scene_prop.<prop>.<trigger>` as (`scene_prop`, `<prop>_<trigger>`), and `key.<edge>` as
    /// (`key`, `<edge>`). Only a key a wait declared is found, so no other lookup changes meaning.
    pub(super) fn event_key(&self, parts: &[String]) -> Option<(String, String)> {
        self.event_key_in(&self.feature, parts)
    }

    /// [`Ctx::event_key`] resolved in the bindings of a named file feature.
    pub(super) fn event_key_in(&self, file_feature: &str, parts: &[String]) -> Option<(String, String)> {
        let key = match parts {
            [name] => (file_feature.to_owned(), name.clone()),
            [feature, name] if feature == "game" => match super::kit::engine_hook(&format!("game_{name}")) {
                Some(hook) => (
                    "game".to_owned(),
                    hook.script.strip_prefix("game_").unwrap_or(&hook.script).to_owned(),
                ),
                None => (feature.clone(), name.clone()),
            },
            [feature, edge] if feature == "key" && matches!(edge.as_str(), "pressed" | "released") => {
                ("key".to_owned(), edge.clone())
            }
            [feature, name] => self.qualify_in(file_feature, feature, name),
            [feature, prop, trigger] if feature == "scene_prop" => {
                ("scene_prop".to_owned(), format!("{prop}_{trigger}"))
            }
            _ => return None,
        };
        self.events.contains_key(&key).then_some(key)
    }

    pub(super) fn event_script(&self, key: &(String, String)) -> String {
        format!("uw_{}_{}", self.pre(&key.0), key.1)
    }

    /// ROADMAP D5k-a: the synthetic event a `wait mission.<trigger>(…)` is heard through. The engine event
    /// itself has no `emit` and no script of its own, so the planner registers it here as an event of the
    /// (pretend) file `mission` with the one value each `on mission.*` listener can bind -- the trigger's
    /// first parameter (`store_trigger_param_1`, forwarded by the trigger `Ctx::mission_wait_forward` makes
    /// in `items.rs`). With the values in `fn_params` like any event, the flow machinery in `flow.rs` treats
    /// the wait exactly like a user-event wait: its hidden listener (`flow_event_listeners`) is a listener of
    /// this synthetic event, and `build_events` makes its dispatch script, which the forwarding trigger
    /// calls. Only the first wait on a trigger registers it; later waits reuse it. The bound name is untyped
    /// (the wait grammar takes no kind, unlike `on mission.<event>(a: agent)`), so the value is a plain number.
    pub(super) fn declare_mission_wait_event(
        &mut self,
        trigger: &str,
        event: &Path,
        span: Span,
    ) -> (String, String) {
        self.declare_synthetic_wait_event(("mission".to_owned(), trigger.to_owned()), event, span)
    }

    /// ROADMAP D5k-a (game family): the synthetic event a `wait game.<hook>(…)` is heard through, keyed
    /// (`game`, bare hook) so [`Ctx::event_key`] finds it for the written `game.<hook>` too. The hook's
    /// first script parameter is forwarded into its dispatch (`Ctx::game_wait_forward` in `items.rs`);
    /// there is no trigger parameter on a `game_*` script, and `hooks.toml`'s channels name only what the
    /// hook answers, so the capture is the one kindless value, as for `mission.*`.
    pub(super) fn declare_game_wait_event(
        &mut self,
        hook: &str,
        event: &Path,
        span: Span,
    ) -> (String, String) {
        self.declare_synthetic_wait_event(("game".to_owned(), hook.to_owned()), event, span)
    }

    /// ROADMAP D5k-a (scene-prop family): the synthetic event a `wait scene_prop.<prop>.<trigger>(…)`
    /// is heard through, keyed (`scene_prop`, `<prop>_<trigger>`). The prop trigger's first parameter is
    /// forwarded into its dispatch (`Ctx::scene_prop_wait_forward` in `items.rs`), one kindless value.
    pub(super) fn declare_scene_prop_wait_event(
        &mut self,
        prop: &str,
        trigger: &str,
        event: &Path,
        span: Span,
    ) -> (String, String) {
        self.declare_synthetic_wait_event(
            ("scene_prop".to_owned(), format!("{prop}_{trigger}")),
            event,
            span,
        )
    }

    /// ROADMAP D5k-a (key family): the synthetic event one edge of a `wait key.<edge>(…)` is heard
    /// through, keyed (`key`, `pressed`/`released`) so [`Ctx::event_key`] finds it for the written
    /// `key.<edge>`. There is no trigger or hook script to forward from: the mission dispatcher's
    /// polling block (`Ctx::key_wait_forward` in `items.rs`) detects the edge and calls this event's
    /// dispatch with the key constant's number (the raw kit value, like a mission trigger's first
    /// parameter -- an id, not a UW thousandths number), so the hidden listener, its guard and the
    /// pending globals are shared with the user-event machinery. Both edges share one prev-state
    /// global per key, so the planner declares both events on the first wait for a key.
    pub(super) fn declare_key_wait_event(
        &mut self,
        pressed: bool,
        event: &Path,
        span: Span,
    ) -> (String, String) {
        let edge = if pressed { "pressed" } else { "released" };
        self.declare_synthetic_wait_event(("key".to_owned(), edge.to_owned()), event, span)
    }

    /// One synthetic wait event under `key`, if the first wait on it has not made it yet: one untyped
    /// value named `value`, in `fn_params` like any event, so the flow machinery treats the wait exactly
    /// like a user-event wait (hidden listener and pending globals shared, see
    /// `declare_mission_wait_event`).
    fn declare_synthetic_wait_event(
        &mut self,
        key: (String, String),
        event: &Path,
        span: Span,
    ) -> (String, String) {
        if !self.events.contains_key(&key) {
            let param = Ident {
                text: "value".to_owned(),
                span: event.span,
            };
            let kinds: Vec<Option<Ident>> = vec![None];
            self.events.insert(
                key.clone(),
                EventInfo {
                    params: vec![param.clone()],
                    kinds: kinds.clone(),
                    path: self.path.clone(),
                    line: span.line,
                    listeners: Vec::new(),
                },
            );
            self.fn_params.insert(
                key.clone(),
                FnParams::new(std::slice::from_ref(&param), &kinds, &vec![None]),
            );
        }
        key
    }

    /// The event whose script this is, as `feature.name`.
    pub(super) fn event_of_script(&self, script: &str) -> Option<String> {
        self.events.keys().find(|key| self.event_script(key) == script).map(|(feature, name)| format!("{feature}.{name}"))
    }

    /// An event as the file being read writes it: its own by name, another file's with the file in front.
    fn event_shown(&self, (feature, name): &(String, String), from: &str) -> String {
        if feature == from { name.clone() } else { format!("{feature}.{name}") }
    }

    /// "there is no event …" with the closest one, for `emit` and `on`.
    fn unknown_event(&self, path: &Path, word: &str) -> Error {
        let wanted = dotted(path);
        let parts: Vec<String> = path.parts.iter().map(|part| part.text.clone()).collect();
        let last = parts.last().cloned().unwrap_or_default();
        if self.user_fn(&parts).is_some() {
            return self.error(path.span, &format!("`{wanted}` is a function, not an event: `{word}` takes an event (`event {last}(…)`)"));
        }
        let near = self
            .events
            .keys()
            .map(|key| (edit_distance(&last, &key.1), key))
            .filter(|(distance, key)| *distance <= (key.1.len().max(last.len()) / 3).max(1))
            .min_by_key(|(distance, _)| *distance)
            .map(|(_, key)| self.event_shown(key, &self.feature));
        let hint = match near {
            Some(near) => format!("did you mean `{word} {near}`?"),
            None if word == "on" => format!(
                "declare your own with `event {last}(…)`; the engine's are `on game.…`, `on mission.…`, \
                 `on key.pressed(…)`, `on key.released(…)`, `on menu.<name>.enter`, `on scene_prop.<name>.…`, \
                 `on item.<name>.…`, `on map_icon.<name>.…` and `on simple_trigger.…`"
            ),
            None => format!("declare it at the top of a file with `event {last}(…)`"),
        };
        self.error(path.span, &format!("there is no event `{wanted}`\n  {hint}"))
    }

    /// `emit quest_done(3)`: every listener runs now, before the next statement.
    pub(super) fn emit_stmt(&mut self, call: &Call) -> Result<(), Error> {
        let parts: Vec<String> = call.callee.parts.iter().map(|part| part.text.clone()).collect();
        let Some(key) = self.event_key(&parts) else { return Err(self.unknown_event(&call.callee, "emit")) };
        let params = &self.events[&key].params;
        let arity = params.len();
        if call.args.len() != arity {
            let names: Vec<&str> = params.iter().map(|param| param.text.as_str()).collect();
            let takes = if arity == 0 { "no values".to_owned() } else { format!("{arity} value(s) ({})", names.join(", ")) };
            return Err(self.error(
                call.span,
                &format!("event '{}' takes {takes}, but this `emit` gives {}", parts.join("."), call.args.len()),
            ));
        }
        let script = format!("script_{}", self.event_script(&key));
        self.emit_user_call(&parts, &script, arity, call)
    }

    /// `on quest_done(q, giver) when … { … }`: one listener script. The names take the event's values in order, with
    /// the types written in the `event`; a listener that needs none of them writes no parentheses.
    pub(super) fn listener_item(
        &mut self,
        event: &Path,
        bound: &[(Ident, Option<Ident>)],
        when: Option<&Expr>,
        body: &Block,
        span: Span,
    ) -> Result<(), Error> {
        // Called by the flow planner for a wait's hidden listener (`flow_event_listeners`): a scene-prop
        // wait is heard through its synthetic event (`scene_prop.prop_trigger`), so it must go through
        // the ordinary user-event listener path below, not the direct `on scene_prop.…` trigger path.
        self.user_listener_item(event, bound, when, None, body, span)
    }

    /// As [`Ctx::listener_item`], with the written `max <n>` (D5k-b, DIL_V1 §11): a listener whose body
    /// `wait`s is an unnamed flow (`max 1` by default). It is lowered by the flow machinery as the synthetic
    /// flow `on_<event>_<n>` of its file: the event script calls its start script, whose `state == 0` gate
    /// (`flow_scripts`) is the `max 1` rule -- an `emit` that arrives while a copy runs is dropped, never
    /// queued -- and whose steps resume `after` the `wait` from `uw_flow_step`. With no `wait` the listener
    /// stays the plain script below. `max` is validated like an `fn`'s (E-M1-06): a whole number in
    /// 1..=255; without a `wait` it is an error (there is no second copy to limit). With `max N`
    /// the synthetic flow runs as N copies (D3k-b, one global set per copy).
    pub(super) fn listener_item_max(
        &mut self,
        event: &Path,
        bound: &[(Ident, Option<Ident>)],
        when: Option<&Expr>,
        max: Option<&Expr>,
        body: &Block,
        span: Span,
    ) -> Result<(), Error> {
        let parts: Vec<String> = event.parts.iter().map(|part| part.text.clone()).collect();
        if parts.len() == 3 && parts[0] == "scene_prop" {
            let (prop, trigger) = (&parts[1], &parts[2]);
            if let Some(max) = max {
                return Err(self.error(
                    max.span(),
                    &format!(
                        "`max` is for a listener of an event of your own (`on <event>(…) max 1 {{ … }}`): \
                         `on {}` runs inside the engine's own code, so it cannot `wait` for a second copy; \
                         start a flow from it instead (`start f()`)",
                        dotted(event)
                    ),
                ));
            }
            return self.scene_prop_listener(prop, trigger, event, bound, when, body);
        }
        self.user_listener_item(event, bound, when, max, body, span)
    }

    fn user_listener_item(
        &mut self,
        event: &Path,
        bound: &[(Ident, Option<Ident>)],
        when: Option<&Expr>,
        max: Option<&Expr>,
        body: &Block,
        span: Span,
    ) -> Result<(), Error> {
        let parts: Vec<String> = event.parts.iter().map(|part| part.text.clone()).collect();
        let Some(key) = self.event_key(&parts) else { return Err(self.unknown_event(event, "on")) };
        let info = self.events[&key].clone();
        let shown = parts.join(".");
        let written: Vec<&str> = info.params.iter().map(|param| param.text.as_str()).collect();
        if !bound.is_empty() && bound.len() != info.params.len() {
            let write = if written.is_empty() { format!("on {shown}") } else { format!("on {shown}({})", written.join(", ")) };
            return Err(self.error(
                event.span,
                &format!("event '{shown}' gives {} value(s), but {} name(s) are written here: write `{write}`", written.len(), bound.len()),
            ));
        }
        for ((name, kind), declared) in bound.iter().zip(&info.kinds) {
            let Some(kind) = kind else { continue };
            let declared = declared.as_ref().map_or("number", |declared| declared.text.as_str());
            if kind.text != declared {
                return Err(self.error(
                    kind.span,
                    &format!(
                        "'{}' is a {declared} here: the type of an event's value is the one in its `event` line ({}:{}); \
                         leave it out or change it there",
                        name.text, info.path, info.line
                    ),
                ));
            }
        }
        let names: Vec<Ident> = bound.iter().map(|(name, _)| name.clone()).collect();
        if let Some(twice) = repeated(&names) {
            return Err(self.error(twice.span, &format!("'{}' is written twice in this listener", twice.text)));
        }
        // D5k-b: `max` is checked like an `fn`'s (E-M1-06, `declare_flow`). Without a `wait` there is no
        // second copy to limit, so it is an error, as on an `fn`; without `max` a waiting listener is
        // `max 1` (DIL_V1 §11); with `max N` it is a flow of N copies (D3k-b).
        let waits = flow::block_waits(body);
        let max_count = match max {
            None => None,
            Some(max) => {
                let count = match max {
                    Expr::Number { milli, .. } if *milli % 1000 == 0 => *milli / 1000,
                    _ => {
                        return Err(self.error(
                            max.span(),
                            "`max` takes a whole number from 1 to 255, e.g. `max 2`\n  \
                             help: write how many copies of this listener may run at once; \
                             leave out `max` for 1",
                        ));
                    }
                };
                if count < 1 {
                    return Err(self.error(
                        max.span(),
                        &format!(
                            "`max {count}` is too small: a listener runs at least 1 copy, and at most 255 copies at once\n  \
                             help: write a whole number from 1 to 255, e.g. `max 2`; leave out `max` for 1"
                        ),
                    ));
                }
                if count > 255 {
                    return Err(self.error(
                        max.span(),
                        &format!(
                            "`max {count}` is too large: a listener keeps at most 255 copies at once\n  \
                             help: write a whole number from 1 to 255, e.g. `max 2`; leave out `max` for 1"
                        ),
                    ));
                }
                Some(count)
            }
        };
        if let (Some(max), None) = (max, waits) {
            return Err(self.error(
                max.span(),
                "`max` limits the copies of a flow, and this listener has no `wait`: nothing in it runs \
                 alongside the `emit`, so no second copy can overlap the first\n  \
                 help: remove `max`, or add the `wait` it is meant to bound",
            ));
        }
        // D3k-b: every count in 1..=255 is built (one global set per copy, as for an `fn` flow).
        if waits.is_some() {
            return self.flow_listener(&key, &shown, &names, &info, when, body, span, max_count.unwrap_or(1));
        }
        let script = format!("uwon_{}_{}_{}", self.pre(&key.0), key.1, info.listeners.len() + 1);
        let what = format!("on {shown}");
        self.begin_block();
        self.locals.push(BTreeMap::new());
        self.cur_fn_reg = None;
        self.cur_line = span.line;
        let result = (|| {
            self.take_params(&names, &info.kinds)?;
            self.emit("try_begin", Vec::new(), span)?;
            if let Some(when) = when {
                self.debug_when(when, &what, false)?;
                self.when_cond(when, &what)?;
            }
            self.stmts(body)?;
            self.emit("try_end", Vec::new(), Span::default())
        })();
        self.drop_unread_values();
        self.close_script(script.clone(), span.line, result)?;
        let feature = self.feature.clone();
        if let Some(info) = self.events.get_mut(&key) {
            info.listeners.push((script, feature));
        }
        Ok(())
    }

    /// K-OLAY-PARAM: `on scene_prop.<prop>.<trigger>(p: prop, damage: number, …) { … }` — a
    /// trigger in the prop record's own list (`ti_on_scene_prop_<trigger>`). The names written
    /// take the kit's trigger parameters in order (`store_trigger_param_1`, `2`, …); how many
    /// there are and their kinds come from the kit's notes (`kit-meta/anlam/kancalar/ti.json`),
    /// never from a hand list. A `number` parameter is the engine's whole value and is scaled
    /// to UW thousandths once when bound, like any numeric kit getter. Fewer names than the kit
    /// gives are fine (the rest are ignored, as a listener without names does); more are refused
    /// with the kit's count. A scene-prop trigger has no condition block, so `when` opens the body.
    fn scene_prop_listener(
        &mut self,
        prop: &str,
        trigger: &str,
        event: &Path,
        bound: &[(Ident, Option<Ident>)],
        when: Option<&Expr>,
        body: &Block,
    ) -> Result<(), Error> {
        // Same two spellings as `record_trigger_item` (`items.rs`): `ti_on_scene_prop_<trigger>`
        // first, then `ti_scene_prop_<trigger>` (`deformation_finished`), and the kit tables must
        // own the constant (`scene_props` or `any`). The alias `ti_on_init_scene_prop` answers to
        // `on_init` through `scene_prop_constants`.
        let constants = Self::scene_prop_constants(trigger);
        let constant = constants
            .iter()
            .find(|constant| {
                self.atlas.constant(constant).is_some()
                    && self
                        .data
                        .event_tables
                        .get(constant.as_str())
                        .is_none_or(|owner| owner == "scene_props" || owner == "any")
            })
            .cloned();
        let Some(constant) = constant else {
            return Err(self.error(
                event.span,
                &format!(
                    "the kit has no scene prop event `{}`",
                    constants.first().map_or("", String::as_str)
                ),
            ));
        };
        let Some(reference) = self.record_ref(&["scene_prop".to_owned(), prop.to_owned()]) else {
            return Err(self.error(
                event.span,
                &format!("the kit has no scene prop '{prop}' (nor does this project make one)"),
            ));
        };
        let kit_kinds = kit_hook_param_kinds(&constant).unwrap_or_default();
        if bound.len() > kit_kinds.len() {
            let extra = &bound[kit_kinds.len()].0;
            let shown = format!("scene_prop.{prop}.{trigger}");
            let from_kit = if kit_kinds.is_empty() {
                "takes no value".to_owned()
            } else {
                format!(
                    "gives {} value(s) from the kit ({})",
                    kit_kinds.len(),
                    kit_kinds
                        .iter()
                        .enumerate()
                        .map(|(index, kind)| format!(
                            "trigger_param_{}: {}",
                            index + 1,
                            kind.as_deref().unwrap_or("value")
                        ))
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            };
            return Err(self.error(
                extra.span,
                &format!(
                    "event `{shown}` {from_kit}, but {} name(s) are written here",
                    bound.len()
                ),
            ));
        }
        for (_, written) in bound {
            if let Some(kind) = written {
                if !self.is_kind(&kind.text) && !matches!(kind.text.as_str(), "number" | "bool") {
                    return Err(self.error(
                        kind.span,
                        &format!("'{}' is not a kind of object", kind.text),
                    ));
                }
            }
        }
        self.begin_block();
        self.locals.push(BTreeMap::new());
        let mut result = Ok(());
        for (index, (name, written)) in bound.iter().enumerate() {
            let local = format!(":{}", name.text);
            let kit_kind = kit_kinds.get(index).cloned().flatten();
            let effective = written.as_ref().map(|kind| kind.text.clone()).or(kit_kind);
            result = self.emit(
                &format!("store_trigger_param_{}", index + 1),
                vec![Arg::Local(local.clone())],
                name.span,
            );
            if result.is_err() {
                break;
            }
            if effective.as_deref() == Some("number") {
                result = self.emit(
                    "val_mul",
                    vec![Arg::Local(local.clone()), Arg::Int(1000)],
                    name.span,
                );
                if result.is_err() {
                    break;
                }
            }
            let local_kind = effective.filter(|kind| !matches!(kind.as_str(), "number" | "bool"));
            self.declare_local(&name.text, &local, local_kind);
        }
        if let (Ok(()), Some(condition)) = (&result, when) {
            let what = format!(
                "on scene_prop.{prop}.{}",
                event.parts.last().map_or(trigger, |part| part.text.as_str())
            );
            result = self
                .debug_when(condition, &what, true)
                .and_then(|()| self.when_cond(condition, &what));
        }
        if result.is_ok() {
            result = self.stmts(body);
        }
        self.locals.pop();
        let ops = self.end_block();
        result?;
        let name = reference.strip_prefix("spr_").unwrap_or(&reference).to_owned();
        self.scene_prop_triggers.push((name, constant, ops));
        Ok(())
    }

    /// D5k-b: a listener whose body `wait`s, as an unnamed flow (DIL_V1 §11). The synthetic flow
    /// `on_<event>_<n>` of the listener's file is registered in `flows` (with its own fid, so its state
    /// globals and [`crate::Lowered::flows`] entry are stable like any flow's) and its start script is
    /// registered as the listener instead of an `uwon_…` script: the event script calls it with the
    /// values, the parameters are taken as an `fn`'s, the `when` is tested in the usual `try_begin`
    /// around the start (a failing `when` never engages the running mark), and [`Ctx::flow_body`] writes
    /// the start body -- whose first `try_begin`/`eq state, 0` is the `max 1` gate: a second `emit`
    /// while the state is not 0 falls into its `else_try` and is dropped -- plus the step script that
    /// `uw_flow_step` calls to resume after each `wait`. No `fn` can be called or started by the
    /// synthetic name (it is in `flows`, not in `fns`); a written name that collides is stepped around.
    fn flow_listener(
        &mut self,
        key: &(String, String),
        shown: &str,
        names: &[Ident],
        info: &EventInfo,
        when: Option<&Expr>,
        body: &Block,
        span: Span,
        copies: i64,
    ) -> Result<(), Error> {
        let listener_feature = self.feature.clone();
        let mut synth = format!("on_{}_{}", key.1, info.listeners.len() + 1);
        while self.flows.contains_key(&(listener_feature.clone(), synth.clone()))
            || self.fns.contains_key(&(listener_feature.clone(), synth.clone()))
        {
            synth.push('_');
        }
        // The unnamed flow belongs to the file the listener is written in, not to the event's
        // file: its body is lowered in this file's scope (`self.feature` is this file), and a
        // listener of another file's event must get the same synthetic flow there.
        let fid = fid_for_flow(&mut self.flows_lock, &listener_feature, &synth);
        // D3k-b: the listener's written `max` is its synthetic flow's copies count in the lock.
        self.flows_lock.set_copies(&listener_feature, &synth, copies);
        if fid > flow::FLOWS_MAX {
            return Err(self.error(
                span,
                &format!(
                    "a mod has at most {} functions that `wait`; this listener is one more",
                    flow::FLOWS_MAX
                ),
            ));
        }
        let synth_ident = Ident { text: synth.clone(), span };
        let def = flow::FlowDef {
            span,
            path: self.path.clone(),
            source: self.source.clone(),
            params: names.iter().map(|name| name.text.clone()).collect(),
            body: body.clone(),
        };
        self.flows.insert(
            (listener_feature.clone(), synth.clone()),
            flow::FlowInfo { fid, def: Rc::new(def) },
        );
        let kinds: Vec<Option<Ident>> = (0..names.len()).map(|index| info.kinds.get(index).cloned().flatten()).collect();
        self.fn_params
            .insert((listener_feature.clone(), synth.clone()), FnParams::new(names, &kinds, &vec![None; names.len()]));
        let script = format!("uw_{}_{}", self.pre(&listener_feature), synth);
        let what = format!("on {shown}");
        self.begin_block();
        self.locals.push(BTreeMap::new());
        self.cur_fn_reg = None;
        self.cur_line = span.line;
        let result = (|| {
            self.take_params(names, &info.kinds)?;
            self.emit("try_begin", Vec::new(), span)?;
            if let Some(when) = when {
                self.debug_when(when, &what, false)?;
                self.when_cond(when, &what)?;
            }
            self.flow_body(&synth_ident)?;
            self.emit("try_end", Vec::new(), Span::default())
        })();
        self.drop_unread_values();
        self.close_script(script.clone(), span.line, result)?;
        if let Some(info) = self.events.get_mut(key) {
            info.listeners.push((script, listener_feature));
        }
        Ok(())
    }

    /// A listener names all the event's values, also the ones it has no use for: the reads of those are left out (the
    /// kit warns about a local nobody reads).
    fn drop_unread_values(&mut self) {
        let (Some(ops), Some(lines)) = (self.blocks.last_mut(), self.block_lines.last_mut()) else { return };
        let unread: Vec<usize> = (0..ops.len())
            .filter(|&at| {
                ops[at].name == "store_script_param"
                    && !ops.iter().enumerate().any(|(other, op)| other != at && op.args.contains(&ops[at].args[0]))
            })
            .collect();
        for at in unread.into_iter().rev() {
            ops.remove(at);
            lines.remove(at);
        }
    }

    /// The script of every event, once all its listeners are known: the values it was given go to each of them. An
    /// event nobody hears is an empty script, so raising it is valid.
    pub(super) fn build_events(&mut self) -> Vec<Error> {
        let mut errors = Vec::new();
        for (key, info) in self.events.clone() {
            self.feature = key.0.clone();
            self.file = key.0.clone();
            self.path = info.path.clone();
            let at = Span { line: info.line, ..Span::default() };
            let count = if info.listeners.is_empty() { 0 } else { engine_params(&info.params, &info.kinds) };
            let values: Vec<Arg> = (1..=count).map(|n| Arg::Local(format!(":_uw_value{n}"))).collect();
            self.begin_block();
            self.locals.push(BTreeMap::new());
            self.cur_fn_reg = None;
            let result = (|| {
                for (index, value) in values.iter().enumerate() {
                    self.emit("store_script_param", vec![value.clone(), Arg::Int(index as i64 + 1)], at)?;
                }
                for (listener, _) in &info.listeners {
                    let mut args = vec![Arg::Name(format!("script_{listener}"))];
                    args.extend(values.iter().cloned());
                    self.emit("call_script", args, at)?;
                }
                Ok(())
            })();
            if let Err(error) = self.close_script(self.event_script(&key), info.line, result) {
                errors.push(error);
            }
        }
        errors
    }

    /// E-M1-08: an event raised again while its own listeners run, directly or through functions and other events.
    /// A flow started on the way ends the search: a copy that already runs is not started again (`max`), and what
    /// follows its `wait` runs after the listeners are done.
    pub(super) fn check_event_cycles(&self) -> Vec<Error> {
        let flows: BTreeSet<String> = self.flows.keys().map(|(f, name)| format!("uw_{}_{name}", self.pre(f))).collect();
        let bodies: BTreeMap<&str, &[Op]> = self.scripts.iter().map(|(name, ops)| (name.as_str(), ops.as_slice())).collect();
        let callee = |op: &'_ Op| match op.args.first() {
            Some(Arg::Name(target)) if op.name == "call_script" => {
                let script = target.trim_start_matches("script_");
                Some(script.strip_prefix("cf_").filter(|plain| bodies.contains_key(plain)).unwrap_or(script).to_owned())
            }
            _ => None,
        };
        let mut errors = Vec::new();
        let mut told: BTreeSet<String> = BTreeSet::new();
        for key in self.events.keys() {
            let start = self.event_script(key);
            if told.contains(&start) {
                continue; // part of a circle already reported
            }
            // the shortest way back: script → the one that calls it
            let mut from: BTreeMap<String, String> = BTreeMap::new();
            let mut todo = VecDeque::from([start.clone()]);
            while let Some(script) = todo.pop_front() {
                for next in bodies.get(script.as_str()).copied().unwrap_or_default().iter().filter_map(callee) {
                    if !flows.contains(&next) && !from.contains_key(&next) {
                        from.insert(next.clone(), script.clone());
                        todo.push_back(next);
                    }
                }
            }
            let Some(last) = from.get(&start).cloned() else { continue };
            let mut way = vec![last.clone()];
            while way.last() != Some(&start) {
                way.push(from[way.last().expect("not empty")].clone());
            }
            way.reverse();
            told.extend(way.iter().cloned());
            let (file, line) = self.emit_place(&last, &start);
            let shown = self.event_shown(key, &file);
            let message = if way.len() == 2 {
                format!("`emit {shown}` inside a listener of `{shown}` would call itself forever")
            } else {
                let steps: Vec<String> = way
                    .iter()
                    .chain([&start])
                    .filter(|script| !script.starts_with("uwon_"))
                    .map(|script| self.event_of_script(script).unwrap_or_else(|| self.fn_name(script)))
                    .collect();
                format!(
                    "`emit {shown}` here runs inside a listener of `{shown}`, so it would call itself forever ({})",
                    steps.join(" -> ")
                )
            };
            errors.push(Error {
                file,
                line,
                message: format!(
                    "{message}\n  the listeners run at the `emit`: raise it later (`after 1 second {{ … }}`, or a flow that \
                     waits first), or use another event for the second step"
                ),
                ..Default::default()
            });
        }
        errors
    }

    /// E-M1-08 through a flow. The start script writes the run's mark before its own steps go, so a second
    /// `start` finds the copy running and is ignored (`max 1`): that alone ends a flow which raises an event in
    /// front of its first `wait` and hears a listener start it again. A `f.cancel_all()` on the way clears that
    /// mark, though, and the `start f()` after it (in the flow's first steps, or in a listener the `emit` runs)
    /// takes the free place and runs those steps once more: the flow calls itself, for ever.
    ///
    /// Only statements written straight in a body count. A cancel behind an `if` is the documented restart
    /// (`if again == 1 { again = 0; f.cancel_all(); new = start f() }`), which ends after one turn; one after the
    /// first `wait` runs once the old copy has left its start script.
    pub(super) fn check_flow_event_cycles(&self) -> Vec<Error> {
        let bodies: BTreeMap<&str, &[Op]> = self.scripts.iter().map(|(name, ops)| (name.as_str(), ops.as_slice())).collect();
        let callee = |op: &'_ Op| match op.args.first() {
            Some(Arg::Name(target)) if op.name == "call_script" => {
                let script = target.trim_start_matches("script_");
                Some(script.strip_prefix("cf_").filter(|plain| bodies.contains_key(plain)).unwrap_or(script).to_owned())
            }
            _ => None,
        };
        // Does `from` reach `target`? A listener starts the flow from a function of another file as easily.
        let reaches = |from: &str, target: &str| {
            let mut seen: BTreeSet<String> = BTreeSet::new();
            let mut todo: Vec<String> = bodies.get(from).copied().unwrap_or_default().iter().filter_map(callee).collect();
            while let Some(script) = todo.pop() {
                if script == target {
                    return true;
                }
                if !seen.insert(script.clone()) {
                    continue;
                }
                if let Some(ops) = bodies.get(script.as_str()) {
                    todo.extend(ops.iter().filter_map(callee));
                }
            }
            false
        };
        let mut errors = Vec::new();
        for (feature, name) in self.flows.keys() {
            let me = (feature.clone(), name.clone());
            let start = format!("uw_{}_{name}", self.pre(feature));
            let state = Arg::Global(format!("$uw_{}_{name}__state", self.pre(feature)));
            // The flow a written call names (`f`, `mill.f`), read in `file`: one part is this file's own flow,
            // two name another one. `cancel_all` on it is the cancel of its run.
            let named = |parts: &[Ident], file: &str| match parts {
                [one] => Some((file.to_owned(), one.text.clone())),
                [other, one] => Some(self.qualify_in(file, &other.text, &one.text)),
                _ => None,
            };
            let target_of = |call: &Call, file: &str| named(&call.callee.parts, file);
            let cancels_me = |call: &Call, file: &str| {
                call.args.is_empty()
                    && call.callee.parts.split_last().is_some_and(|(last, _)| last.text == "cancel_all")
                    && call
                        .callee
                        .parts
                        .split_last()
                        .and_then(|(_, object)| named(object, file))
                        .is_some_and(|found| found == me)
            };
            // a listener's own statements run at depth 1 (`emit` wraps them in one `try_begin`); does it clear the
            // run's mark straight away, and does it start the flow after doing so?
            let listener_restarts = |script: &str| {
                let mut cleared = false;
                let mut depth = 0i64;
                for op in bodies.get(script).copied().unwrap_or_default() {
                    match op.name.as_str() {
                        "try_begin" | "try_for_range" => {
                            depth += 1;
                            continue;
                        }
                        "try_end" => {
                            depth -= 1;
                            continue;
                        }
                        _ => {}
                    }
                    if depth != 1 {
                        continue;
                    }
                    if op.name == "assign" && op.args.first() == Some(&state) && op.args.get(1) == Some(&Arg::Int(0)) {
                        cleared = true;
                        continue;
                    }
                    if cleared && callee(op).is_some_and(|next| next == start) {
                        return true;
                    }
                }
                false
            };
            // The flow's own first steps: the statements written straight in front of its first `wait`
            // (`wait f()` included). An `if` or a loop is skipped: its guard is what makes a restart run once.
            let mut cleared: Option<u32> = None;
            let mut hit: Option<(String, u32)> = None;
            for stmt in &self.flows[&me].def.body {
                if flow::block_waits(std::slice::from_ref(stmt)).is_some() {
                    break;
                }
                match stmt {
                    Stmt::Call(call) => {
                        if cancels_me(call, feature) {
                            cleared = cleared.or(Some(call.span.line));
                        }
                    }
                    Stmt::Start { call, .. } => {
                        if let (Some(line), Some(found)) = (cleared, target_of(call, feature)) {
                            if found == me {
                                hit = Some((feature.clone(), line));
                                break;
                            }
                        }
                    }
                    Stmt::Emit { call, .. } => {
                        let parts: Vec<String> = call.callee.parts.iter().map(|part| part.text.clone()).collect();
                        let Some(key) = self.event_key_in(feature, &parts) else { continue };
                        let listeners = self.events[&key].listeners.clone();
                        let restarts = listeners
                            .iter()
                            .any(|(listener, _)| listener == &start || reaches(listener, &start));
                        if !restarts {
                            continue;
                        }
                        // The mark may be cleared by the flow before the `emit`, or by the listener itself: in
                        // both, the start that follows finds the place free.
                        if let Some(line) = cleared {
                            hit = Some((feature.clone(), line));
                            break;
                        }
                        let self_clearing = listeners.iter().find(|(listener, _)| listener_restarts(listener));
                        if let Some((listener, listener_file)) = self_clearing {
                            let line = self
                                .script_origins
                                .iter()
                                .find(|origin| origin.script == *listener)
                                .and_then(|origin| {
                                    origin
                                        .ops
                                        .iter()
                                        .rev()
                                        .find(|(op, _)| op == "assign")
                                        .map(|(_, line)| *line)
                                })
                                .unwrap_or(call.span.line);
                            hit = Some((listener_file.clone(), line));
                            break;
                        }
                    }
                    _ => {}
                }
            }
            let Some((file, line)) = hit else { continue };
            let shown = self.event_shown(&me, &file);
            errors.push(Error {
                file,
                line,
                message: format!(
                    "`{shown}` calls itself forever: `{shown}.cancel_all()` clears the mark that keeps a second \
                     copy out (`max 1`) before `{shown}` reaches its first `wait`, and the `start {shown}()` that \
                     follows it (in the flow's first steps, or in a listener an `emit` runs) takes the free place, \
                     so every start runs those steps once more\n  \
                     help: keep the cancel and the restart behind a `var` flag that stops after one turn \
                     (`if again == 1 {{ again = 0; {shown}.cancel_all(); start {shown}() }}`), or move them after \
                     the flow's first `wait` (`wait 1 second` in front of them)"
                ),
                ..Default::default()
            });
        }
        errors
    }

    /// The file and line where `script` (a function or a listener) calls `target`.
    fn emit_place(&self, script: &str, target: &str) -> (String, u32) {
        let file = self
            .events
            .values()
            .flat_map(|info| &info.listeners)
            .find(|(listener, _)| listener == script)
            .map(|(_, feature)| feature.clone())
            .or_else(|| self.fns.keys().find(|(f, name)| format!("uw_{}_{name}", self.pre(f)) == script).map(|(f, _)| f.clone()))
            .unwrap_or_default();
        let wanted = Arg::Name(format!("script_{target}"));
        let line = self
            .scripts
            .iter()
            .find(|(name, _)| name == script)
            .and_then(|(_, ops)| ops.iter().position(|op| op.name == "call_script" && op.args.first() == Some(&wanted)))
            .and_then(|index| self.script_origins.iter().find(|origin| origin.script == script)?.ops.get(index))
            .map_or(0, |(_, line)| *line);
        (file, line)
    }
}

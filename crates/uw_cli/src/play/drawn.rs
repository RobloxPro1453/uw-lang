//! The modder's own screens while playing: what stands on one is written line by line, from the top, and what can be
//! clicked has a number. Where things stand is the game's business; only their order is kept here.

use super::*;
use uw_sim::Overlay;

/// Something on a screen that answers to the player.
#[derive(Clone, PartialEq, Debug)]
pub(super) struct Part {
    pub(super) id: i64,
    pub(super) said: String,
    /// what its line begins with: `Praven: Put in 500` is the one in that line
    pub(super) of: String,
}

fn answers(kind: &str) -> bool {
    matches!(kind, "button" | "game_button" | "in_game_button" | "check_box" | "slider" | "number_box" | "combo_button" | "combo_label" | "listbox" | "text_box" | "simple_text_box") || kind.starts_with("image_button")
}

/// A frame of the game, in thousandths of a second: long enough for a screen that looks again four times a second.
const FRAME: i64 = 300;

/// `prsnt_bank_book` -> `BankBook`, as the modder writes it.
pub(super) fn title(name: &str) -> String {
    let own = ["prsnt_", "mnu_"].into_iter().find_map(|prefix| name.strip_prefix(prefix)).unwrap_or(name);
    uw_core::pascal::camel(own, true)
}

impl Play {
    /// Only the presentations of the modder's `records` are opened, not the game's own.
    pub(super) fn keep_drawn(&mut self, records: Option<&BTreeSet<String>>) {
        let world = Rc::clone(&self.world);
        let names = world.names.get("presentations");
        let own = |id: i64| names.and_then(|names| names.get(id as usize)).is_some_and(|name| records.is_some_and(|records| records.contains(name)));
        self.now.vm.presentations.retain(|id, _| own(*id));
    }

    pub(super) fn show_drawn(&mut self, back: Option<usize>) {
        let Some(id) = self.now.vm.current_presentation else { return };
        let world = Rc::clone(&self.world);
        let name = world.names.get("presentations").and_then(|names| names.get(id as usize)).cloned().unwrap_or_default();
        self.did(&name);
        let hears = self.now.vm.presentations.get(&id).is_some_and(|triggers| !triggers.on_event_state_change.is_empty());
        let mut parts = Vec::new();
        let mut said = |all: Vec<&Overlay>, play: &Play| {
            let mut all = all;
            all.sort_by_key(|one| (-one.position.y_um, one.position.x_um, one.layer));
            let (mut lines, mut line) = (Vec::new(), String::new());
            let mut up = None;
            for one in all {
                // the frame and the ground of a panel are no pictures of anything
                if one.kind == "mesh" && play.world.names.get("meshes").and_then(|names| names.get(one.mesh as usize)).is_some_and(|name| name.ends_with("white_plane")) {
                    continue;
                }
                let text = play.shown(&one.text).replace('\n', "\n   ");
                let what = match one.kind.as_str() {
                    "check_box" => if one.value == 1 { "[x]" } else { "[ ]" }.to_owned(),
                    "slider" | "number_box" => format!("<{} of {} to {}>", one.value, one.boundaries.0, one.boundaries.1),
                    "progress" => format!("|{} of {}|", one.value, one.boundaries.1),
                    "combo_button" | "combo_label" | "listbox" => format!("({})", usize::try_from(one.value).ok().and_then(|at| one.items.get(at)).map_or("nothing chosen", String::as_str)),
                    "text_box" | "simple_text_box" => format!("[{text}]"),
                    kind if kind.starts_with("mesh") || kind.starts_with("image_button") => "(a picture)".to_owned(),
                    _ if text.trim().is_empty() => continue,
                    _ => text,
                };
                if up.is_some_and(|up| up != one.position.y_um) {
                    lines.push(std::mem::take(&mut line));
                }
                up = Some(one.position.y_um);
                line.push_str(if line.is_empty() { " " } else { "   " });
                if hears && answers(&one.kind) {
                    parts.push(Part { id: one.layer, said: what.clone(), of: line.split("   ").next().unwrap_or_default().trim().to_owned() });
                    line.push_str(&format!("{}. ", parts.len()));
                }
                line.push_str(&what);
            }
            if !line.is_empty() {
                lines.push(line);
            }
            lines
        };
        // what is in a list stands apart from the rest
        let (inside, outside): (Vec<&Overlay>, Vec<&Overlay>) = self.now.vm.visible_overlays().into_iter().filter(|one| one.presentation == Some(id)).partition(|one| one.container > 0);
        let mut lines = said(outside, self);
        let inside = said(inside, self);
        if !inside.is_empty() {
            lines.push(" ----".to_owned());
            lines.extend(inside);
        }
        for line in &lines {
            self.bare(&name, line);
        }
        let begun = self.heard.len();
        self.say(format!("== {} ==", title(world.name(&name))));
        for line in lines {
            self.say(line);
        }
        self.now.face = Rc::from(self.heard.get(begun..).unwrap_or_default().trim_end());
        self.now.screen = Screen::Drawn { parts, back };
    }

    /// Lets the screen live for a moment, and shows what became of it.
    fn drawn_goes_on(&mut self, before: i64, back: Option<usize>, frames: i64) {
        for _ in 0..frames {
            let Some(id) = self.now.vm.current_presentation else { break };
            let name = self.drawn_name(id);
            self.run_with(&name, |vm| vm.presentation_frame(FRAME).map(|()| true));
        }
        match self.now.vm.current_presentation {
            Some(now) if now == before || self.now.vm.presentations.contains_key(&now) => self.show_drawn(back),
            _ => {
                if self.now.vm.current_presentation.is_none() {
                    self.say("(the screen closes)");
                }
                self.now.screen = Screen::Map;
                if !self.follow(back, false, 0) {
                    match back {
                        Some(menu) => self.open(menu, 0),
                        None => self.say("(back on the map)"),
                    }
                }
                self.rest();
            }
        }
    }

    pub(super) fn drawn_name(&self, id: i64) -> String {
        self.world.names.get("presentations").and_then(|names| names.get(id as usize)).cloned().unwrap_or_default()
    }

    /// Clicks on a part, or gives it a value.
    pub(super) fn touch(&mut self, choice: usize, given: Option<&str>) -> Result<(), String> {
        let Screen::Drawn { parts, back } = self.now.screen.clone() else { return Err("no screen is open".to_owned()) };
        let part = choice.checked_sub(1).and_then(|n| parts.get(n)).ok_or("there is no such thing on the screen")?;
        let screen = self.now.vm.current_presentation.unwrap_or(-1);
        let one = self.now.vm.overlay(part.id).cloned().ok_or("that is not there any more")?;
        let (mut value, mut text) = (0, None);
        match one.kind.as_str() {
            "check_box" => value = given.and_then(number).unwrap_or(i64::from(one.value != 1)),
            "slider" | "number_box" => {
                let (least, most) = one.boundaries;
                // the end of a number box is one further than it goes
                let most = most - i64::from(one.kind == "number_box");
                value = given.and_then(number).filter(|value| (least..=most).contains(value)).ok_or(format!("say how much, from {least} to {most}: put {choice} {most}"))?;
            }
            "combo_button" | "combo_label" | "listbox" => {
                let there = one.items.join(", ");
                let at = given.map(|given| one.items.iter().position(|item| item.to_lowercase().contains(&given.to_lowercase())).ok_or(format!("no `{given}` to choose; there is: {there}")));
                value = at.transpose()?.unwrap_or((one.value as usize + 1) % one.items.len().max(1)) as i64;
            }
            "text_box" | "simple_text_box" => text = Some(given.ok_or(format!("say what to write: put {choice} Some words"))?.to_owned()),
            _ => {}
        }
        if let Some(shown) = self.vm().overlays.get_mut(&part.id) {
            shown.value = value;
            if let Some(text) = &text {
                shown.text.clone_from(text);
            }
        }
        // what was asked for before the click is done with
        let vm = self.vm();
        vm.current_menu = None;
        vm.screen_returned = false;
        vm.v09.current_screen.clear();
        let name = self.drawn_name(screen);
        self.run_with(&name, |vm| vm.presentation_event_state_change(part.id, value, text.as_deref()).map(|()| true));
        self.drawn_goes_on(screen, back, 1);
        Ok(())
    }

    /// Some seconds pass while a screen is open.
    pub(super) fn watch(&mut self, seconds: i64) -> Result<(), String> {
        let Screen::Drawn { back, .. } = self.now.screen.clone() else { return Err("seconds pass only while a screen of the mod is open; say: wait 5 hours".to_owned()) };
        let screen = self.now.vm.current_presentation.unwrap_or(-1);
        self.drawn_goes_on(screen, back, (seconds * 1000 + FRAME - 1) / FRAME);
        Ok(())
    }

    /// As the Escape key does.
    pub(super) fn shut(&mut self) {
        let Screen::Drawn { back, .. } = self.now.screen.clone() else { return };
        self.vm().close_presentation();
        self.drawn_goes_on(-1, back, 0);
    }
}

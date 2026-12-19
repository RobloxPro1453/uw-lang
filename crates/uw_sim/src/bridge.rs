//! Compiler-record bridge for presentations (V11).
//!
//! `uw_sim` cannot make `uw_core` a normal dependency (`uw_core` already
//! dev-depends on `uw_sim`, see `tests/common/bridge.rs`), so this bridge
//! carries core-agnostic mirrors of the compiler records: the host converts
//! `uw_core::Presentation` operations with the same small `to_sim_ops`
//! mapping it uses for scripts and calls [`Vm::load_presentations`] once.
//!
//! Loading a build's presentation list does three things for each
//! [`PresentationRecord`]:
//!
//! * resolves and binds its engine name `prsnt_<name>` (the id lowered
//!   `screen` code passes to `start_presentation`), so a script that starts
//!   `prsnt_x` by name reaches the same slot and trigger set;
//! * maps `on_load`, `on_run` and the `others` trigger names
//!   (`ti_on_presentation_event_state_change`,
//!   `ti_on_presentation_mouse_enter_leave`,
//!   `ti_on_presentation_mouse_press`) into [`PresentationTriggers`] and
//!   calls [`Vm::register_presentation`];
//! * records the presentation's name, flags and mesh in
//!   [`Vm::presentation_infos`], readable with [`Vm::presentation_info`],
//!   [`Vm::current_presentation_info`] and [`Vm::presentation_id`] so a host
//!   or preview can tell which presentation owns the engine's single active
//!   slot ([`Vm::current_presentation`]).
//!
//! Loading is all-or-nothing: a record with an empty/invalid name, an unknown
//! or duplicated trigger, a duplicate name or an id collision leaves the Vm
//! untouched (no triggers, no name bindings, no allocated ids). Empty names
//! and duplicate names are refused instead of silently replacing a screen.
//!
//! Trigger parameters reach every trigger body through the existing
//! `trigger_params` contract (`store_trigger_param_1`, `_2`, `_3` and the
//! 1-based `store_trigger_param`): an invocation clears the previous
//! invocation's parameters before it sets its own, and a parameter an event
//! does not supply reads 0 (`store_trigger_param_1/2/3` all default to 0).
//! `ti_on_presentation_load` carries none; `ti_on_presentation_run` carries
//! the elapsed milliseconds as parameter 1
//! (`header_triggers.py:100-101`); `ti_on_presentation_event_state_change`
//! carries the overlay id and the value (`header_triggers.py:102-104`);
//! `ti_on_presentation_mouse_enter_leave` carries the overlay id and 0/1
//! (`header_triggers.py:105-107`); `ti_on_presentation_mouse_press` carries
//! the overlay id and 0/1/2 (`header_triggers.py:108-110`).

use std::collections::BTreeSet;
use std::fmt;

use crate::{Op, PresentationTriggers, Vm};

/// The kit's engine-name prefix for presentations (`prsnt_<name>`).
pub const PRESENTATION_PREFIX: &str = "prsnt_";

/// The `ti_on_presentation_*` triggers accepted in [`PresentationRecord::others`].
pub const PRESENTATION_OTHER_TRIGGERS: &[&str] = &[
    "ti_on_presentation_event_state_change",
    "ti_on_presentation_mouse_enter_leave",
    "ti_on_presentation_mouse_press",
];

/// One lowered presentation as the bridge receives it: the fields of
/// `uw_core::Presentation` in simulator operand form.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PresentationRecord {
    /// Bare presentation name (`uw_<feature>_<screen>`); the bridge prefixes
    /// `prsnt_` unless the name already carries it.
    pub name: String,
    /// Kit presentation flags (`prsntf_read_only`, …), kept as metadata.
    pub flags: Vec<String>,
    /// Optional background mesh name (`mesh_*`), kept as metadata.
    pub mesh: Option<String>,
    pub on_load: Vec<Op>,
    pub on_run: Vec<Op>,
    /// `(ti_on_presentation_* trigger name, body)` for the event triggers.
    pub others: Vec<(String, Vec<Op>)>,
}

/// What the bridge knows about one loaded presentation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresentationInfo {
    pub id: i64,
    /// Full engine name, `prsnt_<name>`.
    pub name: String,
    pub flags: Vec<String>,
    pub mesh: Option<String>,
}

/// Why [`Vm::load_presentations`] refused a batch. The Vm is unchanged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PresentationLoadError {
    /// The record's name is empty or whitespace only.
    EmptyName,
    /// The name has surrounding/embedded whitespace, control characters, or
    /// is only the `prsnt_` prefix.
    InvalidName { name: String },
    /// Two records (in the batch or against an already loaded presentation)
    /// claim the same engine name.
    DuplicateName { name: String },
    /// The resolved id is already owned by another presentation or trigger
    /// registration.
    DuplicateId { id: i64, name: String },
    /// `others` names a trigger that is not one of the three presentation
    /// event triggers.
    UnknownTrigger { presentation: String, trigger: String },
    /// A presentation lists the same event trigger twice, or lists
    /// `ti_on_presentation_load` / `ti_on_presentation_run` in `others`
    /// where the dedicated `on_load` / `on_run` fields already apply.
    DuplicateTrigger { presentation: String, trigger: String },
}

impl fmt::Display for PresentationLoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PresentationLoadError::EmptyName => write!(f, "presentation name is empty"),
            PresentationLoadError::InvalidName { name } => {
                write!(f, "presentation name '{name}' is not a valid engine name")
            }
            PresentationLoadError::DuplicateName { name } => {
                write!(f, "presentation '{name}' is already loaded")
            }
            PresentationLoadError::DuplicateId { id, name } => {
                write!(f, "presentation '{name}' maps to id {id}, which is already registered")
            }
            PresentationLoadError::UnknownTrigger { presentation, trigger } => {
                write!(f, "presentation '{presentation}' has unknown event trigger '{trigger}'")
            }
            PresentationLoadError::DuplicateTrigger { presentation, trigger } => {
                write!(f, "presentation '{presentation}' lists trigger '{trigger}' twice or in the wrong place")
            }
        }
    }
}

impl std::error::Error for PresentationLoadError {}

/// Validates a record name and returns its full engine name (`prsnt_*`).
fn engine_name(name: &str) -> Result<String, PresentationLoadError> {
    if name.trim().is_empty() {
        return Err(PresentationLoadError::EmptyName);
    }
    if name.chars().any(|c| c.is_whitespace() || c.is_control()) || name != name.trim() {
        return Err(PresentationLoadError::InvalidName { name: name.to_owned() });
    }
    let full = if name.starts_with(PRESENTATION_PREFIX) {
        name.to_owned()
    } else {
        format!("{PRESENTATION_PREFIX}{name}")
    };
    if full == PRESENTATION_PREFIX {
        return Err(PresentationLoadError::InvalidName { name: name.to_owned() });
    }
    Ok(full)
}

/// Maps a record's trigger fields to [`PresentationTriggers`] with strict
/// trigger-name checking.
fn build_triggers(
    record: &PresentationRecord,
    presentation: &str,
) -> Result<PresentationTriggers, PresentationLoadError> {
    let mut triggers = PresentationTriggers {
        on_load: record.on_load.clone(),
        on_run: record.on_run.clone(),
        ..Default::default()
    };
    let mut seen_event: BTreeSet<&str> = BTreeSet::new();
    for (trigger, ops) in &record.others {
        match trigger.as_str() {
            "ti_on_presentation_event_state_change" => {
                if !seen_event.insert("event_state_change") {
                    return Err(PresentationLoadError::DuplicateTrigger {
                        presentation: presentation.to_owned(),
                        trigger: trigger.clone(),
                    });
                }
                triggers.on_event_state_change = ops.clone();
            }
            "ti_on_presentation_mouse_enter_leave" => {
                if !seen_event.insert("mouse_enter_leave") {
                    return Err(PresentationLoadError::DuplicateTrigger {
                        presentation: presentation.to_owned(),
                        trigger: trigger.clone(),
                    });
                }
                triggers.on_mouse_enter_leave = ops.clone();
            }
            "ti_on_presentation_mouse_press" => {
                if !seen_event.insert("mouse_press") {
                    return Err(PresentationLoadError::DuplicateTrigger {
                        presentation: presentation.to_owned(),
                        trigger: trigger.clone(),
                    });
                }
                triggers.on_mouse_press = ops.clone();
            }
            // The dedicated fields own load/run; seeing them here is either
            // a duplicate or a misplaced trigger.
            "ti_on_presentation_load" | "ti_on_presentation_run" => {
                return Err(PresentationLoadError::DuplicateTrigger {
                    presentation: presentation.to_owned(),
                    trigger: trigger.clone(),
                });
            }
            other => {
                return Err(PresentationLoadError::UnknownTrigger {
                    presentation: presentation.to_owned(),
                    trigger: other.to_owned(),
                });
            }
        }
    }
    Ok(triggers)
}

impl Vm {
    /// Loads a build's presentations into the Vm: binds each `prsnt_<name>`
    /// id, registers its five trigger bodies and records its
    /// [`PresentationInfo`]. All-or-nothing; see the module documentation.
    pub fn load_presentations(
        &mut self,
        records: &[PresentationRecord],
    ) -> Result<Vec<PresentationInfo>, PresentationLoadError> {
        // Pass 1: validate names and trigger lists before touching the Vm.
        let mut planned: Vec<(String, PresentationTriggers, &PresentationRecord)> =
            Vec::with_capacity(records.len());
        let mut names: BTreeSet<String> = BTreeSet::new();
        for record in records {
            let full = engine_name(&record.name)?;
            if !names.insert(full.clone())
                || self.presentation_infos.values().any(|info| info.name == full)
            {
                return Err(PresentationLoadError::DuplicateName { name: full });
            }
            let triggers = build_triggers(record, &full)?;
            planned.push((full, triggers, record));
        }
        if planned.is_empty() {
            return Ok(Vec::new());
        }

        // Pass 2: resolve ids, rolling the name table back on any collision.
        let saved_named = self.named_ids.clone();
        let saved_unbound = self.unbound_names.clone();
        let saved_next = self.next_auto_id;
        let mut ids = Vec::with_capacity(planned.len());
        let mut seen_ids: BTreeSet<i64> = BTreeSet::new();
        for (full, _, _) in &planned {
            let id = self.resolve_name(full);
            if seen_ids.contains(&id)
                || self.presentations.contains_key(&id)
                || self.presentation_infos.contains_key(&id)
            {
                self.named_ids = saved_named;
                self.unbound_names = saved_unbound;
                self.next_auto_id = saved_next;
                return Err(PresentationLoadError::DuplicateId { id, name: full.clone() });
            }
            seen_ids.insert(id);
            ids.push(id);
        }

        // Commit.
        let mut infos = Vec::with_capacity(planned.len());
        for ((full, triggers, record), id) in planned.into_iter().zip(ids) {
            self.presentations.insert(id, triggers);
            let info = PresentationInfo {
                id,
                name: full.clone(),
                flags: record.flags.clone(),
                mesh: record.mesh.clone(),
            };
            self.presentation_infos.insert(id, info.clone());
            self.bind_name(full, id);
            infos.push(info);
        }
        Ok(infos)
    }

    /// The bridge metadata of loaded presentation `id`, if it was loaded
    /// through [`Vm::load_presentations`].
    pub fn presentation_info(&self, id: i64) -> Option<&PresentationInfo> {
        self.presentation_infos.get(&id)
    }

    /// The bridge metadata of the presentation that currently owns the
    /// active presentation slot ([`Vm::current_presentation`]).
    pub fn current_presentation_info(&self) -> Option<&PresentationInfo> {
        self.current_presentation.and_then(|id| self.presentation_infos.get(&id))
    }

    /// The id of a loaded presentation by its name, accepting either the bare
    /// name (`uw_c_calc`) or the engine name (`prsnt_uw_c_calc`).
    pub fn presentation_id(&self, name: &str) -> Option<i64> {
        let full = if name.starts_with(PRESENTATION_PREFIX) {
            name.to_owned()
        } else {
            format!("{PRESENTATION_PREFIX}{name}")
        };
        self.presentation_infos
            .values()
            .find(|info| info.name == full)
            .map(|info| info.id)
    }
}

//! Saved-game load simulation for flows and `flows.lock` generations (ROADMAP D4k-c/D7).
//!
//! A lowered mod keeps its running flows in globals (state, due time, per-copy
//! generation, kept locals, pending event flags). The build's `flows.lock` gives
//! each flow a `fid`, a `gen` (the shape generation) and a `copies` count. When a
//! flow's state structure changes, the lock's `gen` goes up; a body-only change
//! keeps the same fingerprint and `gen`.
//!
//! The game does not run scripts while loading a save; the build's loading step
//! uses the lock to decide which saved copies survive. This module models that
//! decision without loading the game:
//!
//! - [`Vm::save_flows`] snapshots the global table, the two campaign clock fields
//!   and the [`FlowSpec`] list of the build that saved;
//! - [`Vm::load_flows`] restores the snapshot into the current build and cancels
//!   every saved copy whose flow is gone, whose `copies` changed, or whose lock
//!   `gen` differs from the current build's `gen`. Cancelling sets the copy's
//!   `$uw_...__state` (or `$uw_...__copy<i>__state`) to `0`, the same thing
//!   `h.cancel()` does; a copy of a flow whose `gen` is unchanged is kept and
//!   continues with the current build's scripts.
//!
//! The model is deliberately about flow state and the campaign clock: other
//! engine/record state (slots, screens, parties, RNG) is outside this snapshot.

use std::collections::BTreeMap;

use crate::Vm;

/// One flow as a build's `flows.lock` describes it, plus the prefix its runtime
/// globals use.
///
/// `prefix` is the name between `$uw_` and `__state` in the lowered globals:
/// `uw_<module>_<flow>` with the leading `uw_` stripped. For a feature `m` and
/// flow `f` the default prefix from [`FlowSpec::new`] is `m_f`; tests that lower
/// through a module prefix can use [`FlowSpec::with_prefix`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlowSpec {
    /// Feature/file key in `flows.lock` (the table name).
    pub feature: String,
    /// Flow name in `flows.lock` (the key inside the feature's table).
    pub name: String,
    /// The handle's flow number; a saved copy is matched to the current build by
    /// this number, as the engine's handle does.
    pub fid: i64,
    /// The lock's shape generation (`gen`): bumps when the flow's saved-state
    /// shape changes, stays for a body-only edit.
    pub generation: i64,
    /// How many copies may run at once (`max N`, 1 when no `max` was written).
    pub copies: i64,
    /// Global-name prefix after `$uw_` and before `__state` (`<module>_<flow>`).
    pub prefix: String,
}

impl FlowSpec {
    /// A spec whose global prefix is the usual `format!("{feature}_{name}")`.
    pub fn new(
        feature: impl Into<String>,
        name: impl Into<String>,
        fid: i64,
        generation: i64,
        copies: i64,
    ) -> Self {
        let feature = feature.into();
        let name = name.into();
        let prefix = format!("{feature}_{name}");
        Self { feature, name, fid, generation, copies, prefix }
    }

    /// A spec with an explicit global prefix (the part after `$uw_` and before
    /// `__state`, e.g. `<module>_<flow>` from `Lowered::modules` when the module
    /// differs from the feature key).
    pub fn with_prefix(
        feature: impl Into<String>,
        name: impl Into<String>,
        fid: i64,
        generation: i64,
        copies: i64,
        prefix: impl Into<String>,
    ) -> Self {
        Self {
            feature: feature.into(),
            name: name.into(),
            fid,
            generation,
            copies,
            prefix: prefix.into(),
        }
    }

    /// The `$uw_...__state` global of copy `copy` (`0` for a single-copy flow;
    /// the copy suffix only exists for `max N > 1`).
    pub fn state_global(&self, copy: i64) -> String {
        if self.copies <= 1 {
            format!("$uw_{}__state", self.prefix)
        } else {
            format!("$uw_{}__copy{copy}__state", self.prefix)
        }
    }
}

/// A saved campaign snapshot for flow load simulation: the global table, game
/// clock and the build's flow specs at save time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlowSave {
    pub globals: BTreeMap<String, i64>,
    pub current_hours: i64,
    pub time_of_day: i64,
    /// The `flows.lock` view of the build that wrote the save.
    pub flows: Vec<FlowSpec>,
}

/// Why [`Vm::load_flows`] cancelled a saved copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CancelReason {
    /// The flow's shape generation changed in `flows.lock` (states changed):
    /// saved copies of the old generation are cancelled on load.
    StaleGeneration { saved_gen: i64, current_gen: i64 },
    /// The flow still has the same `fid` and `gen`, but its copy count changed;
    /// the old globals do not describe the current copy layout.
    CopiesChanged { saved_copies: i64, current_copies: i64 },
    /// The flow name changed under the same `fid`, or its global prefix did;
    /// the old globals have no home in the current build.
    NamespaceChanged,
    /// The flow is no longer in the current build (removed or retired).
    Removed,
}

/// One saved copy that [`Vm::load_flows`] cancelled because it had a non-zero
/// state in the save.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CancelledCopy {
    pub feature: String,
    pub name: String,
    pub fid: i64,
    /// Copy index (`0` for single-copy flows).
    pub copy: i64,
    /// The state the saved global held before the load step cleared it.
    pub old_state: i64,
    pub reason: CancelReason,
}

/// One saved running copy (non-zero state) that [`Vm::load_flows`] kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContinuedCopy {
    pub feature: String,
    pub name: String,
    pub fid: i64,
    /// Copy index (`0` for single-copy flows).
    pub copy: i64,
    /// The state the copy is waiting at (kept from the save).
    pub state: i64,
    /// The lock generation of both the save and the current build.
    pub generation: i64,
}

/// What one [`Vm::load_flows`] did to the saved flow copies.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LoadReport {
    /// Saved running copies that were cancelled (their state globals are now 0).
    pub cancelled: Vec<CancelledCopy>,
    /// Saved running copies that continue in the current build.
    pub continued: Vec<ContinuedCopy>,
}

impl Vm {
    /// Snapshots the campaign state a flow load needs: the global table, the
    /// campaign clock (`current_hours`/`time_of_day`) and the build's flow specs.
    ///
    /// `flows` is the saving build's `flows.lock` view (see [`FlowSpec`]). The
    /// snapshot intentionally does not copy slots, screens, parties or the RNG;
    /// it is the load model for flow copies and mod globals.
    pub fn save_flows(&self, flows: &[FlowSpec]) -> FlowSave {
        FlowSave {
            globals: (*self.globals).clone(),
            current_hours: self.current_hours,
            time_of_day: self.time_of_day,
            flows: flows.to_vec(),
        }
    }

    /// Restores a [`FlowSave`] into this VM's current build and cancels stale
    /// saved flow copies the way the game's load step does.
    ///
    /// The global table and campaign clock are replaced by the saved ones. Then
    /// each saved flow is matched to `current` by `fid` (the handle's flow
    /// number):
    ///
    /// - same feature/name, same `gen` and same `copies`: the saved copies are
    ///   kept (a body-only edit kept `gen`, so they continue with this build's
    ///   scripts); non-zero states are reported in [`LoadReport::continued`];
    /// - same flow but a higher `gen` (a shape/state change bumped it): every
    ///   saved copy's state is set to `0`, matching `h.cancel()`, and each
    ///   running copy is reported in [`LoadReport::cancelled`] with
    ///   [`CancelReason::StaleGeneration`];
    /// - copies changed: all saved copies are cancelled with
    ///   [`CancelReason::CopiesChanged`];
    /// - flow absent from `current` (removed/retired): all saved copies are
    ///   cancelled with [`CancelReason::Removed`];
    /// - same `fid` but renamed/prefixed differently: cancelled with
    ///   [`CancelReason::NamespaceChanged`].
    ///
    /// Kept-local, due and event-pending globals of cancelled copies are left in
    /// the restored global table exactly as the save had them, like the game's
    /// cancel path (which clears only the state global); a cancelled copy can
    /// never run because its state is 0, and restarting it overwrites its state
    /// and due/kept slots.
    pub fn load_flows(&mut self, save: &FlowSave, current: &[FlowSpec]) -> LoadReport {
        self.globals = save.globals.clone().into();
        self.current_hours = save.current_hours;
        self.time_of_day = save.time_of_day;

        let mut report = LoadReport::default();
        for saved in &save.flows {
            let now = current.iter().find(|entry| entry.fid == saved.fid);
            let same_flow = now.is_some_and(|entry| {
                entry.feature == saved.feature
                    && entry.name == saved.name
                    && entry.prefix == saved.prefix
            });
            let same_shape = same_flow && now.is_some_and(|entry| {
                entry.generation == saved.generation && entry.copies == saved.copies
            });
            if same_shape {
                let entry = now.expect("same_shape implies a current entry");
                for copy in 0..entry.copies.max(1) {
                    let state = self.globals.get(&entry.state_global(copy)).copied().unwrap_or(0);
                    if state != 0 {
                        report.continued.push(ContinuedCopy {
                            feature: entry.feature.clone(),
                            name: entry.name.clone(),
                            fid: entry.fid,
                            copy,
                            state,
                            generation: entry.generation,
                        });
                    }
                }
                continue;
            }
            let reason = match now {
                None => CancelReason::Removed,
                Some(_) if !same_flow => CancelReason::NamespaceChanged,
                Some(entry) if entry.generation != saved.generation => CancelReason::StaleGeneration {
                    saved_gen: saved.generation,
                    current_gen: entry.generation,
                },
                Some(entry) => CancelReason::CopiesChanged {
                    saved_copies: saved.copies,
                    current_copies: entry.copies,
                },
            };
            for copy in 0..saved.copies.max(1) {
                let name = saved.state_global(copy);
                let old_state = self.globals.get(&name).copied().unwrap_or(0);
                self.globals.insert(name, 0);
                if old_state != 0 {
                    report.cancelled.push(CancelledCopy {
                        feature: saved.feature.clone(),
                        name: saved.name.clone(),
                        fid: saved.fid,
                        copy,
                        old_state,
                        reason: reason.clone(),
                    });
                }
            }
        }
        report
    }
}


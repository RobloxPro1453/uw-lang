//! `flows.lock`: the fid and generation of every flow that waits, kept between builds (ROADMAP D6).
//!
//! A saved copy of a flow carries its fid and gen, so a fid is never renumbered and never given to
//! another flow: the lock only grows. A new flow gets the fid above every fid already locked
//! (retired ones included; 0 stays `none`, as in the handle encoding in `lower::flow`). A flow the
//! build no longer has keeps its line, marked `retired = true`.
//!
//! The fingerprint (computed by the caller, opaque hex text here) is the shape of the flow's saved
//! state. A body-only change keeps the fingerprint, so the gen stays; a shape change arrives with a
//! new fingerprint, and [`FlowsLock::grow`] accepts it together with `gen + 1`, so saved copies of
//! the old gen are cancelled on load. [`FlowsLock::relock`] is the explicit accept (the
//! `native.lock` pattern): it sets a new fingerprint, clears `retired` and resets the gen.
//!
//! The file is plain TOML, one table per feature, sorted, so it diffs cleanly:
//!
//! ```toml
//! [escort]
//! follow = { fid = 2, gen = 3, fingerprint = "bb22", retired = true }
//!
//! [sistemler]
//! stamina = { fid = 1, gen = 1, fingerprint = "aa11" }
//! ```

use std::collections::BTreeMap;

use crate::slots::MAX_LOCK_VALUE;

/// The gen a flow starts at, and the gen [`FlowsLock::relock`] resets to.
pub const INITIAL_GEN: i64 = 1;

/// One locked flow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlowEntry {
    /// The flow's number for ever (never reused; 0 is `none` and never locked).
    pub fid: i64,
    /// The shape generation: bumps by one on every fingerprint (shape) change.
    pub r#gen: i64,
    /// The shape fingerprint the caller computed for this flow (hex text; empty only for an entry
    /// allocated by [`FlowsLock::fid_for`] before its first [`FlowsLock::grow`]).
    pub fingerprint: String,
    /// The flow is no longer in the build (its line stays, so its fid is never given away).
    pub retired: bool,
    /// How many copies of the flow may run at once (`max N`, D3k-b; 1 when no `max` was written).
    /// Recorded by declaration during lowering ([`FlowsLock::set_copies`]); [`FlowsLock::grow`] never
    /// resets it. Written to the file only when it is not 1 (like `retired = false`), so a lock of
    /// only single-copy flows is byte-identical to the pre-`max` format. A copies change is part of
    /// the saved-state shape: the flow's fingerprint mixes it in (in `flow_scripts`), so `grow`
    /// bumps the gen exactly as for a fingerprint change.
    pub copies: i64,
    /// Build-local only (never written to the file): the flow is mission-bound (D3k-c), set by
    /// `flow_scripts` while lowering and read by the map stepper's cancellation prelude.
    pub mission_bound: bool,
}

/// What one [`FlowsLock::grow`] did to one flow (at most one change per flow per grow).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FlowChange {
    /// A flow seen for the first time got the next fid.
    Started {
        feature: String,
        name: String,
        fid: i64,
        /// [`INITIAL_GEN`].
        r#gen: i64,
    },
    /// The fingerprint changed: the new one is locked and the gen went up by one, so saved copies
    /// of the old gen are cancelled on load.
    GenBumped {
        feature: String,
        name: String,
        fid: i64,
        old_gen: i64,
        new_gen: i64,
        old_fingerprint: String,
        new_fingerprint: String,
    },
    /// The flow is no longer in the build; its fid stays locked.
    Retired {
        feature: String,
        name: String,
        fid: i64,
        r#gen: i64,
    },
    /// A retired flow is in the build again and keeps its fid. When its fingerprint also changed,
    /// the gen went up by one as in [`FlowChange::GenBumped`].
    ReusedAfterRetire {
        feature: String,
        name: String,
        fid: i64,
        old_gen: i64,
        new_gen: i64,
        old_fingerprint: String,
        new_fingerprint: String,
    },
}

impl FlowChange {
    /// The feature of the flow that changed.
    pub fn feature(&self) -> &str {
        match self {
            FlowChange::Started { feature, .. }
            | FlowChange::GenBumped { feature, .. }
            | FlowChange::Retired { feature, .. }
            | FlowChange::ReusedAfterRetire { feature, .. } => feature,
        }
    }

    /// The name of the flow that changed.
    pub fn name(&self) -> &str {
        match self {
            FlowChange::Started { name, .. }
            | FlowChange::GenBumped { name, .. }
            | FlowChange::Retired { name, .. }
            | FlowChange::ReusedAfterRetire { name, .. } => name,
        }
    }

    /// `<feature>.<name>`, the path reports and `--relock` take.
    pub fn path(&self) -> String {
        format!("{}.{}", self.feature(), self.name())
    }
}

/// The fids and generations locked so far, per feature and flow name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FlowsLock {
    flows: BTreeMap<String, BTreeMap<String, FlowEntry>>,
}

impl FlowsLock {
    /// An empty lock (a mod that has never had a flow).
    pub fn new() -> FlowsLock {
        FlowsLock::default()
    }

    /// Reads `flows.lock` text: per feature, `name = { fid = …, gen = …, fingerprint = "…"` plus
    /// optional `retired = true }`. Fids start at 1 (0 is `none`), gens at [`INITIAL_GEN`], no two
    /// flows may share a fid, and no other keys are allowed in an entry.
    pub fn parse(text: &str) -> Result<FlowsLock, String> {
        let table: toml::Table = text.parse().map_err(|e| format!("flows.lock: {e}"))?;
        let mut lock = FlowsLock::new();
        let mut seen: BTreeMap<i64, String> = BTreeMap::new();
        for (feature, flows) in table {
            let toml::Value::Table(flows) = flows else {
                return Err(format!(
                    "flows.lock: `{feature}` must be a table of `name = {{ fid = …, gen = …, fingerprint = \"…\" }}` lines"
                ));
            };
            for (name, value) in flows {
                let toml::Value::Table(entry) = &value else {
                    return Err(format!(
                        "flows.lock: `{feature}.{name}` must be an inline table like `{{ fid = 1, gen = 1, fingerprint = \"…\" }}`"
                    ));
                };
                if let Some(other) = entry
                    .keys()
                    .find(|k| {
                        !matches!(
                            k.as_str(),
                            "fid" | "gen" | "fingerprint" | "retired" | "copies"
                        )
                    })
                {
                    return Err(format!(
                        "flows.lock: `{feature}.{name}` has an unknown key `{other}`"
                    ));
                }
                let int = |field: &str| -> Result<i64, String> {
                    entry
                        .get(field)
                        .and_then(toml::Value::as_integer)
                        .ok_or_else(|| {
                            format!(
                                "flows.lock: `{feature}.{name}` must carry `{field} = <number>`"
                            )
                        })
                };
                let fid = int("fid")?;
                if fid < 1 {
                    return Err(format!(
                        "flows.lock: `{feature}.{name}` has fid {fid}, but flow ids start at 1 (0 is none)"
                    ));
                }
                if fid > MAX_LOCK_VALUE {
                    return Err(format!(
                        "flows.lock: `{feature}.{name}` has fid {fid}, but flow ids stop at {MAX_LOCK_VALUE}"
                    ));
                }
                let generation = int("gen")?;
                if generation < INITIAL_GEN {
                    return Err(format!(
                        "flows.lock: `{feature}.{name}` has gen {generation}, but generations start at {INITIAL_GEN}"
                    ));
                }
                if generation > MAX_LOCK_VALUE {
                    return Err(format!(
                        "flows.lock: `{feature}.{name}` has gen {generation}, but generations stop at {MAX_LOCK_VALUE}"
                    ));
                }
                let Some(fingerprint) = entry.get("fingerprint").and_then(toml::Value::as_str)
                else {
                    return Err(format!(
                        "flows.lock: `{feature}.{name}` has no `fingerprint = \"…\"`"
                    ));
                };
                if fingerprint.is_empty() {
                    return Err(format!(
                        "flows.lock: `{feature}.{name}` has an empty fingerprint (placeholders exist only in memory during a build)"
                    ));
                }
                if !fingerprint.bytes().all(|b| b.is_ascii_hexdigit()) {
                    return Err(format!(
                        "flows.lock: `{feature}.{name}` fingerprint \"{fingerprint}\" is not hex (builds write 16 hex digits)"
                    ));
                }
                let retired = match entry.get("retired") {
                    None => false,
                    Some(v) => v.as_bool().ok_or_else(|| {
                        format!("flows.lock: `{feature}.{name}` `retired` must be true or false")
                    })?,
                };
                // Old locks have no `copies` key: a single copy (the pre-`max` shape).
                let copies = match entry.get("copies") {
                    None => 1,
                    Some(v) => {
                        let copies = v.as_integer().ok_or_else(|| {
                            format!("flows.lock: `{feature}.{name}` `copies` must be a number")
                        })?;
                        if !(1..=255).contains(&copies) {
                            return Err(format!(
                                "flows.lock: `{feature}.{name}` has copies {copies}, but a flow keeps 1..=255 copies"
                            ));
                        }
                        copies
                    }
                };
                if let Some(other) = seen.insert(fid, format!("{feature}.{name}")) {
                    return Err(format!(
                        "flows.lock: `{other}` and `{feature}.{name}` both have fid {fid}"
                    ));
                }
                lock.flows.entry(feature.clone()).or_default().insert(
                    name,
                    FlowEntry {
                        fid,
                        r#gen: generation,
                        fingerprint: fingerprint.to_owned(),
                        retired,
                        copies,
                        mission_bound: false,
                    },
                );
            }
        }
        Ok(lock)
    }

    /// The text to write back: a header, then one sorted table per feature. `retired = false` is
    /// omitted (the `native.lock` shorthand), so the text is a byte-stable fixed point of
    /// [`FlowsLock::parse`].
    pub fn to_text(&self) -> String {
        let mut out = String::from(HEADER);
        for (feature, flows) in &self.flows {
            out.push_str(&format!("\n[{}]\n", key(feature)));
            for (name, entry) in flows {
                // `copies = 1` and `retired = false` are the defaults and stay unwritten, so a
                // single-copy, live flow's line is byte-identical to the pre-`copies` format.
                let copies = if entry.copies != 1 {
                    format!(", copies = {}", entry.copies)
                } else {
                    String::new()
                };
                let retired = if entry.retired { ", retired = true" } else { "" };
                out.push_str(&format!(
                    "{} = {{ fid = {}, gen = {}, fingerprint = {}{copies}{retired} }}\n",
                    key(name),
                    entry.fid,
                    entry.r#gen,
                    toml::Value::from(entry.fingerprint.as_str())
                ));
            }
        }
        out
    }

    /// The locked entry of `feature.name`, if it was ever allocated.
    pub fn get(&self, feature: &str, name: &str) -> Option<&FlowEntry> {
        self.flows.get(feature).and_then(|flows| flows.get(name))
    }

    /// Every `(feature, name, entry)`, sorted by feature then name (retired entries included).
    pub fn entries(&self) -> impl Iterator<Item = (&str, &str, &FlowEntry)> {
        self.flows.iter().flat_map(|(feature, flows)| {
            flows
                .iter()
                .map(move |(name, e)| (feature.as_str(), name.as_str(), e))
        })
    }

    /// The fid of `feature.name`: the locked one if it has one (retired included — looking a fid
    /// up never clears `retired`; that is [`FlowsLock::grow`]'s and [`FlowsLock::relock`]'s job),
    /// otherwise the next fid above every locked fid, recorded with [`INITIAL_GEN`] and an empty
    /// fingerprint for the next [`FlowsLock::grow`] to fill in (the `Ctx::slot_for` idiom).
    pub fn fid_for(&mut self, feature: &str, name: &str) -> i64 {
        if let Some(entry) = self.get(feature, name) {
            return entry.fid;
        }
        let fid = self.next_fid();
        self.flows.entry(feature.to_owned()).or_default().insert(
            name.to_owned(),
            FlowEntry {
                fid,
                r#gen: INITIAL_GEN,
                fingerprint: String::new(),
                retired: false,
                copies: 1,
                mission_bound: false,
            },
        );
        fid
    }

    /// Records the written `max` of `feature.name` (D3k-b): the copies count declaration found,
    /// called by `declare_flow`/the listener lowering right after the fid is allocated. It only
    /// sets the count (1..=255; anything else is the declaration error's business and leaves the
    /// count alone): the gen bump for a changed count rides the fingerprint (`flow_scripts` mixes
    /// the count into it), so `grow` reports it once, exactly like a shape change.
    pub fn set_copies(&mut self, feature: &str, name: &str, copies: i64) {
        if !(1..=255).contains(&copies) {
            return;
        }
        if let Some(entry) = self.flows.get_mut(feature).and_then(|flows| flows.get_mut(name)) {
            entry.copies = copies;
        }
    }

    /// How many copies of `feature.name` may run at once: the recorded count, or 1 when the flow
    /// has no entry yet (an old lock line, or a flow allocated outside declaration).
    pub fn copies_of(&self, feature: &str, name: &str) -> i64 {
        self.get(feature, name).map_or(1, |entry| entry.copies.max(1))
    }

    /// Marks `feature.name` mission-bound for this build (D3k-c; build-local, see the field).
    pub fn set_mission_bound(&mut self, feature: &str, name: &str, bound: bool) {
        if let Some(entry) = self.flows.get_mut(feature).and_then(|flows| flows.get_mut(name)) {
            entry.mission_bound = bound;
        }
    }

    /// The lock after a build whose flows are `current` (`(feature, name, fingerprint)` per flow;
    /// a repeated flow keeps its last fingerprint). A new flow is allocated the next fid (in
    /// sorted order, so the input order never renumbers anything), a changed fingerprint accepts
    /// the new shape with `gen + 1`, a flow missing from `current` is retired, and a retired flow
    /// that is back reuses its fid. Nothing is ever removed. Returns what changed, sorted by
    /// `(feature, name)`.
    pub fn grow(&mut self, current: &[(&str, &str, &str)]) -> Vec<FlowChange> {
        let mut present: BTreeMap<(String, String), String> = BTreeMap::new();
        for (feature, name, fingerprint) in current {
            present.insert(
                (feature.to_string(), name.to_string()),
                fingerprint.to_string(),
            );
        }
        let mut changes = Vec::new();
        for ((feature, name), fingerprint) in &present {
            let snapshot = self
                .get(feature, name)
                .map(|e| (e.fid, e.r#gen, e.fingerprint.clone(), e.retired));
            match snapshot {
                None => {
                    let fid = self.next_fid();
                    self.flows.entry(feature.clone()).or_default().insert(
                        name.clone(),
                        FlowEntry {
                            fid,
                            r#gen: INITIAL_GEN,
                            fingerprint: fingerprint.clone(),
                            retired: false,
                            copies: 1,
                            mission_bound: false,
                        },
                    );
                    changes.push(FlowChange::Started {
                        feature: feature.clone(),
                        name: name.clone(),
                        fid,
                        r#gen: INITIAL_GEN,
                    });
                }
                Some((fid, old_gen, old_fingerprint, retired)) => {
                    let entry = self
                        .flows
                        .get_mut(feature)
                        .and_then(|flows| flows.get_mut(name))
                        .expect("snapshot came from this entry");
                    if retired {
                        if !old_fingerprint.is_empty() && old_fingerprint != *fingerprint {
                            entry.r#gen = entry.r#gen.saturating_add(1);
                        }
                        entry.fingerprint.clone_from(fingerprint);
                        entry.retired = false;
                        changes.push(FlowChange::ReusedAfterRetire {
                            feature: feature.clone(),
                            name: name.clone(),
                            fid,
                            old_gen,
                            new_gen: entry.r#gen,
                            old_fingerprint,
                            new_fingerprint: fingerprint.clone(),
                        });
                    } else if entry.fingerprint.is_empty() {
                        // Allocated by `fid_for` during this build's lowering and not yet
                        // fingerprinted (a placeholder cannot come from a file: `parse`
                        // rejects empty fingerprints): filling it in is the flow's start.
                        entry.fingerprint.clone_from(fingerprint);
                        changes.push(FlowChange::Started {
                            feature: feature.clone(),
                            name: name.clone(),
                            fid,
                            r#gen: entry.r#gen,
                        });
                    } else if entry.fingerprint != *fingerprint {
                        entry.r#gen = entry.r#gen.saturating_add(1);
                        entry.fingerprint.clone_from(fingerprint);
                        changes.push(FlowChange::GenBumped {
                            feature: feature.clone(),
                            name: name.clone(),
                            fid,
                            old_gen,
                            new_gen: entry.r#gen,
                            old_fingerprint,
                            new_fingerprint: fingerprint.clone(),
                        });
                    }
                }
            }
        }
        for (feature, flows) in &mut self.flows {
            for (name, entry) in flows {
                if !entry.retired && !present.contains_key(&(feature.clone(), name.clone())) {
                    entry.retired = true;
                    changes.push(FlowChange::Retired {
                        feature: feature.clone(),
                        name: name.clone(),
                        fid: entry.fid,
                        r#gen: entry.r#gen,
                    });
                }
            }
        }
        changes.sort_by(|a, b| (a.feature(), a.name()).cmp(&(b.feature(), b.name())));
        changes
    }

    /// Accepts `fingerprint` as the shape of `feature.name` (the `--relock` accept, as in
    /// `native.lock`): the entry must already be locked, its fid never changes, `retired` is
    /// cleared and the gen resets to [`INITIAL_GEN`].
    pub fn relock(&mut self, feature: &str, name: &str, fingerprint: &str) -> Result<(), String> {
        if fingerprint.is_empty() {
            return Err(format!(
                "flows.lock: relock {feature}.{name}: fingerprint must not be empty"
            ));
        }
        let Some(entry) = self
            .flows
            .get_mut(feature)
            .and_then(|flows| flows.get_mut(name))
        else {
            return Err(format!(
                "flows.lock: relock {feature}.{name}: no such flow in flows.lock"
            ));
        };
        entry.fingerprint = fingerprint.to_owned();
        entry.r#gen = INITIAL_GEN;
        entry.retired = false;
        Ok(())
    }

    /// One above the highest locked fid over all entries, retired included (1 for an empty lock).
    fn next_fid(&self) -> i64 {
        self.flows
            .values()
            .flat_map(|flows| flows.values())
            .map(|e| e.fid)
            .max()
            .unwrap_or(0)
            .saturating_add(1)
    }
}

/// The file header ("header comment as today", as in `slots.lock`/`native.lock`).
const HEADER: &str = "# GENERATED by uw: the fid and generation of every flow that waits. Commit this file and never\n\
                      # renumber it: saved copies carry these numbers. A flow you delete keeps its line (retired)\n\
                      # so its fid is not given to another flow.\n";

/// A TOML key: bare when it can be, quoted otherwise.
fn key(k: &str) -> String {
    if !k.is_empty()
        && k.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        k.to_owned()
    } else {
        toml::Value::from(k).to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "aa11";
    const B: &str = "bb22";
    const C: &str = "cc33";

    #[test]
    fn text_round_trips_sorted_and_is_a_byte_stable_fixed_point() {
        let mut lock = FlowsLock::new();
        lock.grow(&[
            ("sistemler", "stamina", A),
            ("escort", "follow", B),
            ("sistemler", "rage", C),
        ]);
        lock.grow(&[("sistemler", "stamina", A), ("sistemler", "rage", C)]); // escort retired
        let text = lock.to_text();
        assert!(
            text.find("[escort]").unwrap() < text.find("[sistemler]").unwrap(),
            "{text}"
        );
        assert!(
            text.find("rage =").unwrap() < text.find("stamina =").unwrap(),
            "{text}"
        );
        assert!(
            text.contains("follow = { fid = 1, gen = 1, fingerprint = \"bb22\", retired = true }"),
            "{text}"
        );
        assert!(
            text.contains("stamina = { fid = 3, gen = 1, fingerprint = \"aa11\" }"),
            "{text}"
        );
        let again = FlowsLock::parse(&text).unwrap();
        assert_eq!(again, lock);
        assert_eq!(
            again.to_text(),
            text,
            "writing a read-back lock must not move a byte"
        );
        assert_eq!(FlowsLock::parse("").unwrap(), FlowsLock::new());
        assert_eq!(FlowsLock::parse(HEADER).unwrap(), FlowsLock::new());
    }

    #[test]
    fn fids_survive_a_shuffled_input_order() {
        let flows: [(&str, &str, &str); 3] = [("b", "two", B), ("a", "one", A), ("b", "three", C)];
        let mut first = FlowsLock::new();
        first.grow(&flows);
        let mut shuffled = FlowsLock::new();
        shuffled.grow(&[flows[2], flows[0], flows[1]]);
        assert_eq!(
            first, shuffled,
            "allocation follows sorted order, not input order"
        );
        // A later build in yet another order renumbers nothing and only tops up.
        let before: Vec<i64> = first.entries().map(|(_, _, e)| e.fid).collect();
        let changes = first.grow(&[
            ("c", "new", A),
            ("a", "one", A),
            ("b", "three", C),
            ("b", "two", B),
        ]);
        let after: Vec<i64> = first.entries().map(|(_, _, e)| e.fid).collect();
        assert_eq!(&before, &after[..3]);
        assert_eq!(after[3], 4, "the one new flow gets highest + 1: {after:?}");
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0].path(), "c.new");
    }

    #[test]
    fn body_only_change_keeps_the_gen() {
        let mut lock = FlowsLock::new();
        lock.grow(&[("f", "flow", A)]);
        let changes = lock.grow(&[("f", "flow", A)]);
        assert!(changes.is_empty(), "{changes:?}");
        let entry = lock.get("f", "flow").unwrap();
        assert_eq!(entry.r#gen, INITIAL_GEN);
        assert_eq!(entry.fid, 1);
    }

    #[test]
    fn structure_change_bumps_the_gen_once_and_accepts_the_fingerprint() {
        let mut lock = FlowsLock::new();
        lock.grow(&[("f", "flow", A)]);
        let changes = lock.grow(&[("f", "flow", B)]);
        assert_eq!(
            changes,
            [FlowChange::GenBumped {
                feature: "f".into(),
                name: "flow".into(),
                fid: 1,
                old_gen: INITIAL_GEN,
                new_gen: INITIAL_GEN + 1,
                old_fingerprint: A.into(),
                new_fingerprint: B.into(),
            }]
        );
        // The same build again neither bumps nor reports.
        assert!(lock.grow(&[("f", "flow", B)]).is_empty());
        let entry = lock.get("f", "flow").unwrap();
        assert_eq!(
            (entry.r#gen, entry.fingerprint.as_str()),
            (INITIAL_GEN + 1, B)
        );
    }

    #[test]
    fn missing_flow_is_retired_and_its_fid_is_never_reused() {
        let mut lock = FlowsLock::new();
        lock.grow(&[("f", "keep", A), ("f", "gone", B)]);
        let changes = lock.grow(&[("f", "keep", A)]);
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0].path(), "f.gone");
        assert!(matches!(changes[0], FlowChange::Retired { fid: 1, .. }));
        let gone = lock
            .get("f", "gone")
            .expect("a retired flow keeps its line");
        assert!(gone.retired);
        assert_eq!(gone.fid, 1);
        // Already retired: no second report, and a new flow tops up instead of taking fid 1.
        let changes = lock.grow(&[("f", "keep", A), ("f", "fresh", C)]);
        assert_eq!(changes[0].path(), "f.fresh");
        assert_eq!(lock.get("f", "fresh").unwrap().fid, 3);
        assert_eq!(lock.get("f", "gone").unwrap().fid, 1);
    }

    #[test]
    fn a_retired_flow_that_comes_back_reuses_its_fid() {
        let mut lock = FlowsLock::new();
        lock.grow(&[("f", "flow", A)]);
        lock.grow(&[]);
        let changes = lock.grow(&[("f", "flow", A)]);
        assert_eq!(
            changes,
            [FlowChange::ReusedAfterRetire {
                feature: "f".into(),
                name: "flow".into(),
                fid: 1,
                old_gen: INITIAL_GEN,
                new_gen: INITIAL_GEN,
                old_fingerprint: A.into(),
                new_fingerprint: A.into(),
            }]
        );
        assert!(!lock.get("f", "flow").unwrap().retired);
        // Back again with a new shape: fid kept, gen + 1.
        lock.grow(&[]);
        let changes = lock.grow(&[("f", "flow", B)]);
        assert!(
            matches!(&changes[0], FlowChange::ReusedAfterRetire { new_gen, .. } if *new_gen == INITIAL_GEN + 1)
        );
        assert_eq!(lock.get("f", "flow").unwrap().fid, 1);
    }

    #[test]
    fn fid_for_allocates_above_every_locked_fid_and_never_renumbers() {
        let mut lock = FlowsLock::parse(
            "[f]\nold = { fid = 7, gen = 3, fingerprint = \"aa11\", retired = true }\n",
        )
        .unwrap();
        assert_eq!(
            lock.fid_for("f", "old"),
            7,
            "a retired fid is still its fid"
        );
        assert!(
            lock.get("f", "old").unwrap().retired,
            "fid_for alone does not resurrect"
        );
        assert_eq!(lock.fid_for("f", "new"), 8);
        assert_eq!(lock.fid_for("f", "new"), 8);
        assert_eq!(lock.fid_for("g", "other"), 9);
        // Placeholder fingerprints (allocated by `fid_for` this build) are filled in by grow
        // and reported as starts; the retired flow coming back reports its reuse.
        let changes = lock.grow(&[("f", "new", B), ("f", "old", A), ("g", "other", C)]);
        let paths: Vec<String> = changes.iter().map(FlowChange::path).collect();
        assert_eq!(paths, ["f.new", "f.old", "g.other"], "{changes:?}");
        assert!(matches!(changes[0], FlowChange::Started { fid: 8, .. }), "{changes:?}");
        let entry = lock.get("f", "new").unwrap();
        assert_eq!(
            (entry.r#gen, entry.fingerprint.as_str(), entry.retired),
            (INITIAL_GEN, B, false)
        );
    }

    #[test]
    fn relock_accepts_a_fingerprint_resets_the_gen_and_clears_retired() {
        let mut lock = FlowsLock::new();
        lock.grow(&[("f", "flow", A)]);
        lock.grow(&[("f", "flow", B)]);
        lock.grow(&[]); // gen 2, retired
        lock.relock("f", "flow", C).unwrap();
        let entry = lock.get("f", "flow").unwrap();
        assert_eq!(entry.fid, 1);
        assert_eq!(entry.r#gen, INITIAL_GEN);
        assert_eq!(entry.fingerprint, C);
        assert!(!entry.retired);
        assert!(lock.grow(&[("f", "flow", C)]).is_empty());
        let err = lock.relock("f", "nope", C).unwrap_err();
        assert!(err.starts_with("flows.lock: "), "{err}");
        assert!(lock.relock("f", "flow", "").is_err());
    }

    #[test]
    fn grow_reports_every_change_sorted_by_flow() {
        let mut lock = FlowsLock::new();
        lock.grow(&[("b", "bump", A), ("a", "stay", A), ("c", "drop", A)]);
        let changes = lock.grow(&[("b", "bump", B), ("a", "stay", A), ("a", "fresh", A)]);
        let paths: Vec<String> = changes.iter().map(FlowChange::path).collect();
        assert_eq!(paths, ["a.fresh", "b.bump", "c.drop"]);
        assert!(matches!(changes[0], FlowChange::Started { fid: 4, .. }));
        assert!(matches!(changes[1], FlowChange::GenBumped { .. }));
        assert!(matches!(changes[2], FlowChange::Retired { .. }));
    }

    #[test]
    fn copies_default_to_one_are_omitted_and_round_trip_when_written() {
        let mut lock = FlowsLock::new();
        lock.grow(&[("f", "one", A), ("f", "many", B)]);
        lock.set_copies("f", "many", 4);
        let text = lock.to_text();
        // The default is unwritten: a single-copy line keeps the pre-`copies` bytes.
        assert!(text.contains("one = { fid = 2, gen = 1, fingerprint = \"aa11\" }"), "{text}");
        assert!(
            text.contains("many = { fid = 1, gen = 1, fingerprint = \"bb22\", copies = 4 }"),
            "{text}"
        );
        let again = FlowsLock::parse(&text).unwrap();
        assert_eq!(again, lock);
        assert_eq!(again.to_text(), text);
        // An old line without the key reads as one copy; grow keeps a recorded count.
        let mut old = FlowsLock::parse("[f]\nx = { fid = 1, gen = 2, fingerprint = \"aa11\" }\n").unwrap();
        assert_eq!(old.copies_of("f", "x"), 1);
        old.set_copies("f", "x", 3);
        old.grow(&[("f", "x", A)]);
        assert_eq!(old.copies_of("f", "x"), 3, "grow must not reset the recorded count");
        assert_eq!(old.copies_of("f", "absent"), 1);
        for text in [
            "[f]\nx = { fid = 1, gen = 1, fingerprint = \"aa11\", copies = 0 }\n",
            "[f]\nx = { fid = 1, gen = 1, fingerprint = \"aa11\", copies = 256 }\n",
            "[f]\nx = { fid = 1, gen = 1, fingerprint = \"aa11\", copies = \"4\" }\n",
        ] {
            let err = FlowsLock::parse(text).unwrap_err();
            assert!(err.starts_with("flows.lock: ") && err.contains("copies"), "{err} <- {text}");
        }
    }

    #[test]
    fn bad_text_is_refused() {
        let dup = "[f]\na = { fid = 1, gen = 1, fingerprint = \"aa11\" }\ng = { fid = 1, gen = 1, fingerprint = \"bb22\" }\n";
        let err = FlowsLock::parse(dup).unwrap_err();
        assert!(
            err.starts_with("flows.lock: ") && err.contains("both have fid 1"),
            "{err}"
        );
        for text in [
            "[f]\na = { fid = 0, gen = 1, fingerprint = \"aa11\" }\n",
            "[f]\na = { fid = 1, gen = 0, fingerprint = \"aa11\" }\n",
            "[f]\na = { fid = 1, fingerprint = \"aa11\" }\n",
            "[f]\na = { fid = 1, gen = 1 }\n",
            "[f]\na = { fid = 1, gen = 1, fingerprint = \"aa11\", other = true }\n",
            "[f]\na = { fid = 1, gen = 1, fingerprint = \"aa11\", retired = 1 }\n",
            "[f]\na = 3\n",
            "f = 3\n",
        ] {
            let err = FlowsLock::parse(text).unwrap_err();
            assert!(err.starts_with("flows.lock: "), "{err} <- {text}");
        }
    }
}

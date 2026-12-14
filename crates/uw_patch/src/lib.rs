//! The checked patch IR: one checked change to a Native entry (see Patch), with the operation and value types it carries.
//!
//! `Op` and `Value` are defined here: they are the vocabulary the patch IR and uw_lower's lowering
//! (Expr, Cond, Stmt) are both built on, so uw_lower re-exports them from here.

pub mod record;

pub use record::{parse_record_fields, py_record, record_text, same_shape, RecordField};

/// A value inside an operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    /// A Native reference, emitted as a Python string the kit resolves (`"p_town_6"`), also
    /// `$global` and `:local`.
    Ref(String),
    /// A kit constant emitted as a bare Python name, with the module that defines it.
    Const { name: String, module: String },
    Int(i64),
    /// Text, emitted as a Python string literal.
    Text(String),
}

/// One Native operation. `name` may carry flag prefixes the kit understands: `neg|eq`,
/// `this_or_next|gt` (emitted as written: `(neg|eq, a, b)`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Op {
    pub name: String,
    pub args: Vec<Value>,
    /// `file.uw:line`, written next to the generated operation.
    pub origin: String,
}

/// What a patch does to its entry. `path` (on [`Patch`]) is the field it works on; `ops` is the
/// lowered operation block where the action has one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Replace the operation block at `path` with `ops`.
    ReplaceBody,
    /// Append `ops` to the operation block at `path`.
    Append,
    /// Put `ops` in front of the operation block at `path` (`override script.x { …; native(); … }`).
    Prepend,
    /// Replace the text field at `path` (`text "…"`, menu field 2).
    ReplaceText(String),
    /// Add a new option to the menu's option list (`option …`).
    InsertOption { option: NewOption, place: OptionPlace },
    /// Change parts of an existing option (`change option …`); `None` keeps the Native part.
    ChangeOption { id: String, text: Option<String>, condition: Option<Vec<Op>>, consequence: Option<Vec<Op>> },
    /// Remove an existing option (`remove option …`).
    RemoveOption(String),
    /// A new menu appended to the list (`new menu_x …`); `entry` holds its bare name.
    /// `flags` is the kit's packed menu-flags word (menu record field 1: `mnf_*` low, text colour high);
    /// `mesh` is field 3's mesh-name string (`"none"` when unused, as the kit requires).
    NewMenu { flags: u64, text: String, mesh: String, enter: Vec<Op>, options: Vec<NewOption> },
    /// A new simple trigger appended to the list (`every …`, `on enter …`): an entry
    /// `(interval, ops)` with no name, checked every `interval` game hours
    /// (module_simple_triggers.py:15-17). `comment` is a note written above it (`on enter`, T-109).
    NewSimpleTrigger { interval: String, comment: Option<String> },
    /// A new record appended to its list (`troop <id> like <other> { … }`, T-092; `town … like …`,
    /// T-099): `value` is the whole record as Python source (a list literal, the atlas value),
    /// copied from `<other>` with the written fields changed. The module, the list and its entry
    /// name come from the item's own table.
    NewRecord { value: String },
    /// A whole existing record replaced in place (`override troop <id> { … }`, T-118): `value` is the
    /// record as Python source, copied from the Native record with the written fields changed (the
    /// same schema path as [`Action::NewRecord`]). The entry keeps its place in the list, so nothing
    /// that points at it by number shifts.
    ReplaceRecord { value: String },
    /// The operation block at `path` of the `n`-th (from 0) Native dialog line of `state` replaced, or the
    /// patch's `ops` put in front of / after it (`override dialog.<state>[n] …`, K8). Dialog lines have no name, so
    /// a line is found by its state and its place among that state's lines. `how` is `replace`, `prepend` or
    /// `append`.
    LineOps { state: String, n: usize, how: String },
    /// The text field at `path` of that dialog line set.
    LineText { state: String, n: usize, text: String },
    /// The operation block at `path` of the `index`-th entry of an unnamed table (`triggers`,
    /// `simple_triggers`) replaced (`how` = `"replace"`), prepended (`"prepend"`) or appended (`"append"`).
    IndexOps { index: usize, how: String },
    /// New dialog lines (`dialog <troop> <name> { … }`, T-102): whole records of the
    /// `module_dialogs.py` `dialogs` list, put in front of Native's lines for `state` so the mod's
    /// line is the first one scanned there.
    NewDialog { state: String, lines: Vec<NewDialogLine> },
    /// A new script `(entry, ops)` at the end of `scripts`; the body is the patch's `ops` (the core
    /// language: its dispatchers and `fn`s, `uw_core`).
    NewScript,
    /// Triggers appended to the trigger list at `path` of an existing entry (the core language's
    /// mission dispatcher in every single-player mission template).
    AppendTriggers { triggers: Vec<NewTrigger> },
    /// A new presentation `(entry, flags, mesh, triggers)` at the end of `presentations`
    /// (module_presentations.py:13-17; the core language's HUD). `flags` and `mesh` are Python source.
    NewPresentation { flags: String, mesh: String, triggers: Vec<NewTrigger> },
}

/// A trigger of a generated entry: `(head, [conditions], [body])` in a mission template
/// (module_mission_templates.py: interval, delay, rearm, conditions, consequences), `(head, [body])`
/// in a presentation (`conditions: None`). `head` is Python source (`0, 0, 0`, `ti_on_presentation_run`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewTrigger {
    pub head: String,
    pub conditions: Option<Vec<Op>>,
    pub body: Vec<Op>,
}

/// One Native dialog line a `dialog` item makes: the fields of `module_dialogs.py:20-43` (speaker,
/// starting state, condition block, text, ending state, consequence block). The 7th field (the
/// voice-over) is left out, as Native's own lines do when there is none: the kit writes
/// `NO_VOICEOVER` for a shorter line (process_dialogs.py:180-183, kit-meta/records/dialogs.toml:49).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewDialogLine {
    /// Field 0 as Python source: `anyone` (the NPC) or `anyone|plyr` (the player) — the kit's own
    /// spellings (header_dialogs.py:15,22).
    pub speaker: &'static str,
    /// Field 1: the state the line shows in.
    pub state: String,
    /// Field 2: the condition block.
    pub condition: Vec<Op>,
    /// Field 3: the text the line says.
    pub text: String,
    /// Field 4: the state after the line is picked (`close_window` ends the talk,
    /// process_dialogs.py:68).
    pub next: String,
    /// Field 5: the operations picking the line runs.
    pub consequence: Vec<Op>,
    /// `file:line` of the line, for the patch header.
    pub origin: String,
}

/// A menu option written in UW: kit layout module_game_menus.py:28 (id, condition, text,
/// consequence).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewOption {
    /// Without `mno_` (the kit adds it).
    pub id: String,
    pub condition: Vec<Op>,
    pub text: String,
    pub consequence: Vec<Op>,
    pub origin: String,
}

/// Where a new option goes: the end of the list, or after/before an option id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OptionPlace {
    End,
    After(String),
    Before(String),
}

/// One checked change to a Native entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Patch {
    /// Python module of the table (`module_game_menus`).
    pub module: String,
    /// List variable in it (`game_menus`).
    pub var: String,
    /// What `uw_runtime.find` takes: the entry's name, `name#n` when the name repeats.
    pub entry: String,
    /// Field path to the operation block inside the entry.
    pub path: Vec<usize>,
    pub action: Action,
    pub ops: Vec<Op>,
    pub origin: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checked {
    pub name: String,
    pub patches: Vec<Patch>,
    /// `(module, var)` lists the emitter starts empty instead of Native's own list
    /// (empty-base seeds: the list is rebound to `[]` after the native import, so seeded
    /// records/scripts land at the head by position). Empty for ordinary builds.
    pub empty_starts: Vec<(String, String)>,
}

#[cfg(test)]
mod tests {
    use super::*;

    // Op and Value are defined in this crate (uw_lower re-exports them from here): a patch
    // carries the canonical types directly, no copy in between.
    #[test]
    fn op_and_value_are_the_uw_patch_types() {
        let op: Op = Op { name: "assign".into(), args: vec![Value::Int(1)], origin: "t.uw:1".into() };
        let canonical: crate::Op = op;
        assert_eq!(canonical.name, "assign");
        let value: Value = Value::Ref("$gold".into());
        let canonical_value: crate::Value = value;
        assert_eq!(canonical_value, Value::Ref("$gold".into()));
    }

    #[test]
    fn a_patch_and_checked_construct_and_compare() {
        let patch = Patch {
            module: "module_game_menus".into(),
            var: "game_menus".into(),
            entry: "town_1".into(),
            path: vec![4],
            action: Action::ReplaceBody,
            ops: vec![Op { name: "try_begin".into(), args: Vec::new(), origin: "m.uw:3".into() }],
            origin: "m.uw:3".into(),
        };
        let checked = Checked { empty_starts: Vec::new(), name: "m".into(), patches: vec![patch.clone()] };
        assert_eq!(checked.patches[0], patch);
        assert_eq!(checked.patches[0].action, Action::ReplaceBody);
    }

    #[test]
    fn the_generated_entry_parts_construct() {
        let option = NewOption {
            id: "talk".into(),
            condition: Vec::new(),
            text: "Talk".into(),
            consequence: Vec::new(),
            origin: "m.uw:1".into(),
        };
        let action = Action::InsertOption { option, place: OptionPlace::End };
        assert_eq!(action, Action::InsertOption {
            option: NewOption {
                id: "talk".into(),
                condition: Vec::new(),
                text: "Talk".into(),
                consequence: Vec::new(),
                origin: "m.uw:1".into(),
            },
            place: OptionPlace::End,
        });
        let line = NewDialogLine {
            speaker: "anyone",
            state: "start".into(),
            condition: Vec::new(),
            text: "Hello".into(),
            next: "close_window".into(),
            consequence: Vec::new(),
            origin: "m.uw:2".into(),
        };
        assert_eq!(line.state, "start");
        let trigger = NewTrigger { head: "0, 0, 0".into(), conditions: None, body: Vec::new() };
        assert_eq!(trigger.head, "0, 0, 0");
        assert_eq!(OptionPlace::After("a".into()), OptionPlace::After("a".into()));
        assert_ne!(OptionPlace::After("a".into()), OptionPlace::Before("a".into()));
    }
}

//! The global variables of a game. A name has the same place in every game of the process, so a script made ready
//! once reads and writes its globals by place, in whatever copy of a game it runs.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, LazyLock, PoisonError, RwLock};

use crate::Shared;

static PLACES: LazyLock<RwLock<HashMap<Arc<str>, usize>>> = LazyLock::new(RwLock::default);

/// The place of `name`, given to it the first time it is asked for.
pub(crate) fn place(name: &str) -> (Arc<str>, usize) {
    if let Some((name, place)) = PLACES.read().unwrap_or_else(PoisonError::into_inner).get_key_value(name) {
        return (Arc::clone(name), *place);
    }
    let mut places = PLACES.write().unwrap_or_else(PoisonError::into_inner);
    let next = places.len();
    let entry = places.entry(name.into());
    let kept = Arc::clone(entry.key());
    (kept, *entry.or_insert(next))
}

/// A global's name and value, at its place; `None` until something is written there.
type Held = Option<(Arc<str>, i64)>;

/// Global variables by name (`"$x"`); one that was never written is not there.
#[derive(Clone, Default)]
pub struct Globals {
    held: Shared<Vec<Held>>,
}

impl Globals {
    pub fn get(&self, name: &str) -> Option<&i64> {
        let place = *PLACES.read().unwrap_or_else(PoisonError::into_inner).get(name)?;
        self.held.get(place)?.as_ref().map(|(_, value)| value)
    }

    /// Writes a global and gives back the value it had.
    pub fn insert(&mut self, name: impl AsRef<str>, value: i64) -> Option<i64> {
        let (name, place) = place(name.as_ref());
        let old = self.held.get(place).and_then(Option::as_ref).map(|(_, value)| *value);
        self.put(&name, place, value);
        old
    }

    pub fn contains_key(&self, name: &str) -> bool {
        self.get(name).is_some()
    }

    pub fn len(&self) -> usize {
        self.held.iter().flatten().count()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// All of them, in the order of their names.
    pub fn to_map(&self) -> BTreeMap<String, i64> {
        self.held.iter().flatten().map(|(name, value)| (name.to_string(), *value)).collect()
    }

    /// Each name and its value, in the order of the names.
    pub fn iter(&self) -> impl Iterator<Item = (String, &i64)> {
        let mut all: Vec<_> = self.held.iter().flatten().map(|(name, value)| (name.to_string(), value)).collect();
        all.sort();
        all.into_iter()
    }

    /// The value at `place`, 0 when nothing was written there.
    #[inline]
    pub(crate) fn at(&self, place: usize) -> i64 {
        match self.held.get(place) {
            Some(Some((_, value))) => *value,
            _ => 0,
        }
    }

    pub(crate) fn put(&mut self, name: &Arc<str>, place: usize, value: i64) {
        let held = &mut *self.held;
        if held.len() <= place {
            held.resize(place + 1, None);
        }
        match &mut held[place] {
            Some((_, old)) => *old = value,
            empty => *empty = Some((Arc::clone(name), value)),
        }
    }
}

impl std::fmt::Debug for Globals {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.to_map().fmt(f)
    }
}

impl From<BTreeMap<String, i64>> for Globals {
    fn from(values: BTreeMap<String, i64>) -> Self {
        let mut globals = Globals::default();
        for (name, value) in values {
            globals.insert(name, value);
        }
        globals
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_keeps_its_own_values_and_names_come_out_in_order() {
        let mut first = Globals::default();
        assert_eq!(first.insert("$t_b", 2), None);
        assert_eq!(first.insert("$t_a", 1), None);
        let mut copy = first.clone();
        assert_eq!(copy.insert("$t_b", 9), Some(2));
        assert_eq!((first.get("$t_b"), copy.get("$t_b")), (Some(&2), Some(&9)));
        assert_eq!(first.get("$t_never_written"), None);
        assert_eq!(first.len(), 2);
        let names: Vec<String> = first.to_map().into_keys().collect();
        assert_eq!(names, ["$t_a", "$t_b"]);
        assert_eq!(Globals::from(first.to_map()).to_map(), first.to_map());
    }
}

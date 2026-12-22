//! The slots of a game: tens of thousands of values, read by every other operation. Copies of a game have each
//! record's slots together until one of them writes there.

use std::collections::BTreeMap;

use crate::{Shared, SlotSpace};

/// Records and slots below these are found by their number; the few others by search.
const RECORDS: usize = 1 << 14;
const SLOTS: usize = 1 << 10;

/// Every space, in the order its table lies in.
const SPACES: [SlotSpace; SlotSpace::Position as usize + 1] = [
    SlotSpace::Troop,
    SlotSpace::Party,
    SlotSpace::PartyTemplate,
    SlotSpace::Agent,
    SlotSpace::Faction,
    SlotSpace::Item,
    SlotSpace::Scene,
    SlotSpace::Quest,
    SlotSpace::SceneProp,
    SlotSpace::Player,
    SlotSpace::Team,
    SlotSpace::Position,
];

/// The slots of one record.
#[derive(Debug, Clone, Default)]
struct Row {
    low: Vec<Option<i64>>,
    other: BTreeMap<i64, i64>,
}

/// The records of one [`SlotSpace`].
#[derive(Debug, Clone, Default)]
struct Table {
    low: Vec<Option<Shared<Row>>>,
    other: BTreeMap<i64, Shared<Row>>,
}

/// Slot values by `(space, record, slot)`; one that was never written is not there.
#[derive(Debug, Clone, Default)]
pub struct Slots {
    tables: [Shared<Table>; SPACES.len()],
}

/// `number` as a place below `limit`.
#[inline]
fn low(number: i64, limit: usize) -> Option<usize> {
    usize::try_from(number).ok().filter(|at| *at < limit)
}

/// The value at `at`, after making the list long enough.
fn grown<T: Clone>(list: &mut Vec<Option<T>>, at: usize) -> &mut Option<T> {
    if list.len() <= at {
        list.resize(at + 1, None);
    }
    &mut list[at]
}

impl Slots {
    #[inline]
    fn row(&self, space: SlotSpace, record: i64) -> Option<&Row> {
        let table = &*self.tables[space as usize];
        let row = match low(record, RECORDS) {
            Some(at) => table.low.get(at)?.as_ref(),
            None => table.other.get(&record),
        };
        row.map(|row| &**row)
    }

    #[inline]
    pub fn get(&self, key: &(SlotSpace, i64, i64)) -> Option<&i64> {
        let row = self.row(key.0, key.1)?;
        match low(key.2, SLOTS) {
            Some(at) => row.low.get(at)?.as_ref(),
            None => row.other.get(&key.2),
        }
    }

    /// Writes a slot and gives back the value it had.
    pub fn insert(&mut self, key: (SlotSpace, i64, i64), value: i64) -> Option<i64> {
        let table = &mut *self.tables[key.0 as usize];
        let row = match low(key.1, RECORDS) {
            Some(at) => grown(&mut table.low, at).get_or_insert_default(),
            None => table.other.entry(key.1).or_default(),
        };
        match low(key.2, SLOTS) {
            Some(at) => grown(&mut row.low, at).replace(value),
            None => row.other.insert(key.2, value),
        }
    }

    pub fn remove(&mut self, key: &(SlotSpace, i64, i64)) -> Option<i64> {
        self.get(key)?;
        let table = &mut *self.tables[key.0 as usize];
        let row = match low(key.1, RECORDS) {
            Some(at) => table.low[at].as_mut()?,
            None => table.other.get_mut(&key.1)?,
        };
        match low(key.2, SLOTS) {
            Some(at) => row.low[at].take(),
            None => row.other.remove(&key.2),
        }
    }

    /// The slots of one record in order, each with its value.
    pub fn of(&self, space: SlotSpace, record: i64) -> impl Iterator<Item = (i64, i64)> {
        self.row(space, record).into_iter().flat_map(|row| {
            let low = row.low.iter().enumerate().filter_map(|(at, value)| value.map(|value| (at as i64, value)));
            let other = |(slot, value): (&i64, &i64)| (*slot, *value);
            row.other.range(..0).map(other).chain(low).chain(row.other.range(0..).map(other))
        })
    }
}

impl Slots {
    /// Every slot that was written, by space, record and slot.
    pub fn iter(&self) -> impl Iterator<Item = ((SlotSpace, i64, i64), i64)> {
        SPACES.into_iter().flat_map(move |space| {
            let table = &*self.tables[space as usize];
            let low = table.low.iter().enumerate().filter_map(|(at, row)| row.as_ref().map(|_| at as i64));
            let other = |(record, _): (&i64, &Shared<Row>)| *record;
            let records = table.other.range(..0).map(other).chain(low).chain(table.other.range(0..).map(other));
            records.flat_map(move |record| self.of(space, record).map(move |(slot, value)| ((space, record, slot), value)))
        })
    }

    pub fn len(&self) -> usize {
        self.iter().count()
    }

    pub fn is_empty(&self) -> bool {
        self.iter().next().is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slot_is_found_wherever_its_numbers_lie() {
        let mut slots = Slots::default();
        let numbers = [i64::MIN, -1, 0, 7, SLOTS as i64 - 1, SLOTS as i64, RECORDS as i64, i64::MAX];
        for record in numbers {
            for slot in numbers {
                assert_eq!(slots.get(&(SlotSpace::Troop, record, slot)), None);
                assert_eq!(slots.insert((SlotSpace::Troop, record, slot), record ^ slot), None);
            }
        }
        for record in numbers {
            let all: Vec<(i64, i64)> = slots.of(SlotSpace::Troop, record).collect();
            assert_eq!(all, numbers.map(|slot| (slot, record ^ slot)), "in order");
            assert_eq!(slots.get(&(SlotSpace::Party, record, 0)), None, "every space has its own");
        }
        let all: Vec<_> = slots.iter().map(|(key, _)| key).collect();
        assert_eq!(all.len(), numbers.len() * numbers.len());
        assert!(all.is_sorted(), "in the order of their keys");
        assert!(SPACES.iter().enumerate().all(|(at, space)| *space as usize == at));
        let mut copy = slots.clone();
        assert_eq!(copy.remove(&(SlotSpace::Troop, 7, -1)), Some(7 ^ -1));
        assert_eq!(copy.insert((SlotSpace::Troop, 7, 0), 5), Some(7));
        assert_eq!(copy.remove(&(SlotSpace::Troop, 8, 0)), None);
        assert_eq!(copy.get(&(SlotSpace::Troop, 7, -1)), None);
        assert_eq!(slots.get(&(SlotSpace::Troop, 7, 0)), Some(&7), "a copy's write stays in the copy");
    }
}

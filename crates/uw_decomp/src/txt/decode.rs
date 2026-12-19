//! Tagged operand integers -> names (`process_operations.py` `process_param`, read backwards).
//!
//! The kit writes a string operand as `tag_type << 56 | index` (`op_num_value_bits = 56` in
//! `header_common.py`); an integer operand stays itself. [`decode_operand`] is the inverse:
//! values below `1 << 56` are plain integers, everything above splits into tag + index.

use super::TxtMod;
use crate::RawArg;

/// `(tag, atlas table, placeholder prefix)` for the kit's `tag_*` constants
/// (`header_common.py`; values also in `kit-meta/easy/constants.json`).
pub const TAG_TABLES: [(u64, &str, &str); 21] = [
    (3, "strings", "str"),
    (4, "items", "itm"),
    (5, "troops", "trp"),
    (6, "factions", "fac"),
    (7, "quests", "qst"),
    (8, "party_templates", "pt"),
    (9, "parties", "p"),
    (10, "scenes", "scn"),
    (11, "mission_templates", "mt"),
    (12, "menus", "mnu"),
    (13, "scripts", "script"),
    (14, "particle_systems", "psys"),
    (15, "scene_props", "spr"),
    (16, "sounds", "snd"),
    (18, "map_icons", "icon"),
    (19, "skills", "skill"),
    (20, "meshes", "mesh"),
    (21, "presentations", "prsnt"),
    (23, "music", "track"),
    (24, "tableau_materials", "tab"),
    (25, "animations", "anim"),
];

/// One `.txt` operand value as a [`RawArg`]: tagged values resolve through `m`
/// (variables, quick strings, record ids by file order); plain integers stay integers.
pub fn decode_operand(value: i64, m: &TxtMod) -> RawArg {
    if value >= (1i64 << 56) {
        let v = value as u64;
        let tag = v >> 56;
        let index = v & ((1u64 << 56) - 1);
        let known = tag == 1
            || tag == 2
            || tag == 17
            || tag == 22
            || TAG_TABLES.iter().any(|(t, _, _)| *t == tag);
        // Register operands (tag 1) stay the tagged integer, exactly as the atlas holds
        // them (`reg0 = 72057594037927936` in header_common.py): the block printer turns the
        // integer back into the `reg0` constant name, and the project compiler resolves that
        // name to the integer again. A `reg0` string would reach the kit as a bare Python
        // identifier and fail there instead of writing the tagged value.
        if known && tag != 1 {
            return RawArg::Str(m.resolve(tag, index));
        }
    }
    RawArg::Int(value)
}

#[cfg(test)]
mod tests {
    use super::{TAG_TABLES, decode_operand};
    use crate::RawArg;
    use crate::txt::TxtMod;

    fn tagged(tag: i64, index: i64) -> i64 {
        (tag << 56) | index
    }

    fn fixture() -> TxtMod {
        let mut m = TxtMod {
            variables: vec!["g_player_luck".to_owned(), "g_other".to_owned()],
            quick_strings: vec!["hello world".to_owned()],
            ..Default::default()
        };
        m.set_ids(
            "troops",
            vec!["trp_player".to_owned(), "trp_npc1".to_owned()],
        );
        m.set_ids("scripts", vec!["script_game_start".to_owned()]);
        m
    }

    #[test]
    fn plain_small_ints_stay_ints() {
        let m = fixture();
        for v in [0i64, 1, 5, 200, 10_000] {
            assert_eq!(decode_operand(v, &m), RawArg::Int(v), "value {v}");
        }
        // The largest untagged value (tag bits all zero) is still a plain int.
        let boundary = (1i64 << 56) - 1;
        assert_eq!(decode_operand(boundary, &m), RawArg::Int(boundary));
    }

    #[test]
    fn negative_ints_stay_ints() {
        let m = fixture();
        for v in [-1i64, -5, -123_456, -(1i64 << 56)] {
            assert_eq!(decode_operand(v, &m), RawArg::Int(v), "value {v}");
        }
    }

    #[test]
    fn tag_splits_for_special_kinds() {
        let m = fixture();
        // tag 1: register — stays the tagged integer (the atlas form; see decode_operand).
        assert_eq!(decode_operand(tagged(1, 0), &m), RawArg::Int(tagged(1, 0)));
        assert_eq!(decode_operand(tagged(1, 7), &m), RawArg::Int(tagged(1, 7)));
        // tag 2: global variable, by variables.txt order
        assert_eq!(
            decode_operand(tagged(2, 0), &m),
            RawArg::Str("$g_player_luck".into())
        );
        assert_eq!(
            decode_operand(tagged(2, 1), &m),
            RawArg::Str("$g_other".into())
        );
        assert_eq!(decode_operand(tagged(2, 9), &m), RawArg::Str("$g#9".into()));
        // tag 17: local variable (index only; names do not survive compilation)
        assert_eq!(decode_operand(tagged(17, 0), &m), RawArg::Str(":l0".into()));
        assert_eq!(decode_operand(tagged(17, 3), &m), RawArg::Str(":l3".into()));
        // tag 22: quick string, by quick_strings.txt order
        assert_eq!(
            decode_operand(tagged(22, 0), &m),
            RawArg::Str("@hello world".into())
        );
        assert_eq!(decode_operand(tagged(22, 4), &m), RawArg::Str("@#4".into()));
    }

    #[test]
    fn tag_splits_for_record_tables() {
        let m = fixture();
        // tag 5: troops, by troops.txt record order
        assert_eq!(
            decode_operand(tagged(5, 0), &m),
            RawArg::Str("trp_player".into())
        );
        assert_eq!(
            decode_operand(tagged(5, 1), &m),
            RawArg::Str("trp_npc1".into())
        );
        assert_eq!(
            decode_operand(tagged(5, 9), &m),
            RawArg::Str("trp#9".into())
        );
        // tag 13: scripts (ids stored in operand form, `script_` prefix included)
        assert_eq!(
            decode_operand(tagged(13, 0), &m),
            RawArg::Str("script_game_start".into())
        );
        assert_eq!(
            decode_operand(tagged(13, 2), &m),
            RawArg::Str("script#2".into())
        );
    }

    #[test]
    fn unknown_tag_falls_back_to_the_plain_int() {
        let m = fixture();
        for tag in [26i64, 63, 127] {
            let v = tagged(tag, 3);
            assert_eq!(decode_operand(v, &m), RawArg::Int(v), "tag {tag}");
        }
    }

    #[test]
    fn tag_table_covers_every_record_tag_once() {
        // header_common.py tag_* = 1..=25; 1/2/17/22 are special, the rest are in TAG_TABLES.
        let mut tags: Vec<u64> = TAG_TABLES.iter().map(|(t, _, _)| *t).collect();
        tags.extend([1, 2, 17, 22]);
        tags.sort_unstable();
        assert_eq!(tags, (1..=25).collect::<Vec<u64>>());
    }
}

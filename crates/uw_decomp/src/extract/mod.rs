//! One module per Native table that holds operation blocks. Each module only reads the atlas JSON
//! (`Entry::value`) and returns its blocks; it never parses or prints UW.

pub mod dialogs;
pub mod menus;
pub mod mission_templates;
pub mod other;
pub mod presentations;
pub mod scripts;
pub mod triggers;

use crate::Block;
use uw_atlas::Atlas;

/// Every operation block of every table, table by table.
pub fn all(atlas: &Atlas) -> Vec<Block> {
    let mut out = Vec::new();
    out.extend(scripts::blocks(atlas));
    out.extend(menus::blocks(atlas));
    out.extend(dialogs::blocks(atlas));
    out.extend(triggers::blocks(atlas));
    out.extend(mission_templates::blocks(atlas));
    out.extend(presentations::blocks(atlas));
    out.extend(other::blocks(atlas));
    out
}

/// How many fields of every table that should hold an operation block held something [`parse_ops`]
/// could not read. Such a field emits no block, so it would otherwise leave [`all`] without a word;
/// `uw new` prints this count instead of exporting an unreadable body as silent raw text.
pub fn unreadable(atlas: &Atlas) -> usize {
    scripts::unreadable(atlas)
        + menus::unreadable(atlas)
        + dialogs::unreadable(atlas)
        + triggers::unreadable(atlas)
        + mission_templates::unreadable(atlas)
        + presentations::unreadable(atlas)
        + other::unreadable(atlas)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCRIPTS: &str = r#"{
      "schema": 1, "kit_hash": "extract-all", "ops": [], "hooks": [], "ranges": [],
      "tables": {
        "scripts": {"module":"module_scripts","var":"scripts","id_file":"ID_scripts","id_prefix":"script_","entries":[
          {"index":0,"name":"game_start","id":"script_game_start","dup":null,"line":1,
           "value":["game_start",{"list":[[2060,"mnu_camp"]]}]},
          {"index":1,"name":"broken","id":"script_broken","dup":null,"line":2,
           "value":["broken",{"list":[[31,1.5]]}]}
        ]},
        "triggers": {"module":"module_triggers","var":"triggers","id_file":null,"id_prefix":null,"entries":[
          {"index":0,"name":null,"id":null,"dup":null,"line":1,
           "value":[1,0,1,{"list":[[31,"$x",1,1.5]]},{"list":[[4]]}]}
        ]}
      }
    }"#;

    /// `all` loses a field that should be a block but is not; `unreadable` is the count a caller
    /// prints so that loss is never silent.
    #[test]
    fn unreadable_counts_the_blocks_all_holds_back() {
        let atlas = Atlas::from_str(SCRIPTS).expect("inline atlas loads");
        assert_eq!(
            all(&atlas).len(),
            2,
            "the readable script body and the readable trigger consequences"
        );
        assert_eq!(unreadable(&atlas), 2, "the broken script body and the broken trigger conditions");
        // An atlas with no block table at all has nothing to count and nothing to lose.
        let empty =
            Atlas::from_str(r#"{"schema":1,"kit_hash":"empty","ops":[],"hooks":[],"ranges":[],"tables":{}}"#)
                .expect("empty atlas");
        assert_eq!((all(&empty).len(), unreadable(&empty)), (0, 0));
    }
}

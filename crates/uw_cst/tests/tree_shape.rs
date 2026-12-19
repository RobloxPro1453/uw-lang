use std::collections::BTreeSet;

use uw_cst::syntax_kind::SyntaxKind as K;
use uw_cst::{parse, tree};

const SAMPLE: &str = r#"// baslik comment
import a.b as c
const N = 3
const R = #3FA34D
const P = 150%
const H = 15 per second
const D = 6 hours
let live = N + 1
var counter: number = 0
var party.slot: text max 16
fn add(a: number, b: number = 1) -> number {
    let x = a + b * 2 // trailing
    if x > 10 {
        return x
    } else {
        return -x
    }
}
event changed(n: number)
on mission.agent_hit(a: agent) when a.is_alive max 1 {
    let q = count t in troop where t.is_alive
    let s = sum t.level for t in troop where t.is_alive
}
every 0.5 seconds when true {
    let q = count t in troop
}
screen HUD {
    on load {
        let b = ui.button("7")
    }
    background_mesh = mesh.load_window
}
menu camp {
    text = "Camp"
    on enter { }
    option leave "Leave" { }
}
extend menu.x { option more "More" { } }
talk start -> close "Hi" when true { }
new troop.guard_{i} like troop.recruit {
    level 10
    on agent_hit(a: agent) { }
    every 1 hour { }
}
when true {
    on game.start { }
}
override troop.x { level 22 }
override script.y(a) -> number { return a }
class Camp max 16 {
    nights = 0
    fn rest(self) { return 1 }
}
every frame {
    let t = (1, 2)
    let l: list[4] = [1, 2]
    let str = "Merhaba {counter}"
    let n = -counter
    let p = (counter + 1)
    let ok = not false or true
    let i = arr[0]
    let c = f(1, b = 2)
    let r = after 2 seconds { }
    ms {
        (neg|agent_set_speed_modifier, ":a", 150)
        (this_or_next|neg|agent_set_ammo, reg0, 1)
    }
    attempt { require 1 } else attempt { require 2 } else { }
    for x in 0..3 where x > 0 { break }
    while true max 5 { continue }
    after 2 seconds { }
    wait until true
    start go()
    emit changed(1)
    counter += 1
    counter = 2
    l[0] = 3
    go()
    return
}
"#;

#[test]
fn representative_program_has_design_nodes_and_no_diagnostics() {
    let parsed = parse(SAMPLE);
    assert!(!parsed.has_errors(), "diagnostics: {:#?}", parsed.diagnostics);
    assert_eq!(parsed.root.text().to_string(), SAMPLE);

    let kinds: BTreeSet<K> = tree::node_kinds(&parsed.root).into_iter().collect();
    let required = [
        K::FILE,
        K::IMPORT,
        K::CONST,
        K::LET_ITEM,
        K::VAR,
        K::FN,
        K::EVENT,
        K::ON,
        K::EVERY_ITEM,
        K::SCREEN,
        K::MENU,
        K::EXTEND,
        K::TALK,
        K::NEW_RECORD,
        K::WHEN_BLOCK,
        K::OVERRIDE,
        K::CLASS,
        K::CLASS_FIELD,
        K::MENU_OPTION,
        K::RECORD_HANDLER,
        K::RECORD_FIELD,
        K::RECORD_ID_TEMPLATE,
        K::RAW_RECORD_BODY,
        K::PARAM_LIST,
        K::PARAM,
        K::ARG_LIST,
        K::ARG,
        K::TYPE,
        K::BLOCK,
        K::STMT_LET,
        K::STMT_IF,
        K::STMT_RETURN,
        K::STMT_FOR,
        K::STMT_WHILE,
        K::STMT_AFTER,
        K::STMT_WAIT,
        K::STMT_START,
        K::STMT_EMIT,
        K::STMT_REQUIRE,
        K::STMT_ATTEMPT,
        K::STMT_ASSIGN,
        K::STMT_SET_INDEX,
        K::STMT_CALL,
        K::MS_BLOCK,
        K::MS_OP,
        K::MS_ARG,
        K::LITERAL,
        K::TEXT,
        K::PATH,
        K::CALL,
        K::BINARY,
        K::UNARY,
        K::TUPLE,
        K::LIST,
        K::INDEX,
        K::PAREN,
        K::AFTER_EXPR,
        K::AGGREGATE,
        K::RANGE,
    ];
    let missing: Vec<&str> = required
        .iter()
        .filter(|k| !kinds.contains(k))
        .map(|k| k.name())
        .collect();
    assert!(missing.is_empty(), "missing node kinds: {missing:?}");

    // Raw override body is one node whose text is the untouched layout.
    let raw: Vec<String> = parsed
        .root
        .descendants()
        .filter(|n| n.kind() == K::RAW_RECORD_BODY)
        .map(|n| n.text().to_string())
        .collect();
    assert_eq!(raw, vec![" level 22 ".to_string()]);

    // The binary chain sits inside one BINARY node per precedence level.
    let binary: Vec<String> = parsed
        .root
        .descendants()
        .filter(|n| n.kind() == K::BINARY)
        .map(|n| n.text().to_string())
        .collect();
    assert!(binary.iter().any(|b| b.trim() == "a + b * 2"), "binary nodes: {binary:?}");

    assert_eq!(
        tree::comments(&parsed.root),
        vec!["// baslik comment".to_string(), "// trailing".to_string()]
    );
}

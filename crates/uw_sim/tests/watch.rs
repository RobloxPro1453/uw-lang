//! What a test of a module writes down about operands that name something that is not there.

use std::collections::BTreeMap;
use std::sync::Arc;

use uw_sim::host::Host;
use uw_sim::watch::Watch;
use uw_sim::{Arg, Op, Vm};

#[test]
fn an_operand_that_is_not_there_is_written_down() {
    let signatures = [
        ("party_get_slot", "(party_get_slot,<destination>,<party_id>,<slot_no>)"),
        ("troop_get_slot", "(troop_get_slot,<destination>,<troop_id>,<slot_no>)"),
        ("party_is_active", "(party_is_active,<party_id>)"),
        ("no_such_operation", "(no_such_operation,<troop_id>)"),
    ];
    let mut vm = Vm::new();
    // out of order, and not every party at the place of its number
    vm.parties = vec![0, 1, 7, 4];
    let watch = Watch::new(signatures.into_iter(), &BTreeMap::from([("troops".to_owned(), 3)]));
    vm.host = Some(Host { watch: Some(Arc::new(watch)), context: vec!["script_x".to_owned()], ..Host::default() });
    let local = || Arg::Local(":party".into());
    let mut ops = Vec::new();
    for party in [0, 1, 4, 7, 2, 7000, -1] {
        ops.push(Op::new("assign", vec![local(), Arg::Int(party)]));
        ops.push(Op::new("party_get_slot", vec![Arg::Reg(0), local(), Arg::Int(5)]));
    }
    ops.push(Op::neg("party_is_active", vec![Arg::Int(2)]));
    ops.push(Op::new("party_is_active", vec![Arg::Int(4)]));
    for troop in [2, 3] {
        ops.push(Op::new("troop_get_slot", vec![Arg::Reg(0), Arg::Int(troop), Arg::Int(5)]));
        ops.push(Op::new("no_such_operation", vec![Arg::Int(troop)]));
    }
    assert!(vm.run_ops(&ops).unwrap(), "both questions about parties are answered right");
    let host = vm.host.unwrap();
    let problems: Vec<(&str, usize)> = host.problems.iter().map(|p| (p.message.as_str(), p.count)).collect();
    assert_eq!(
        problems,
        [
            ("'party_get_slot' is given a party that is not there", 2),
            ("'party_get_slot' is given no party at all (-1)", 1),
            ("'troop_get_slot' is given a troop that is not there", 1),
            ("'no_such_operation' is given a troop that is not there", 1),
        ]
    );
    assert!(host.unmodelled.contains_key("no_such_operation"));
}

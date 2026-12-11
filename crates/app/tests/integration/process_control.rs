use ophan_app::shared::process_control::build_process_tree_order;

#[test]
fn tree_order_is_descendants_first() {
    let procs = [
        (10, None),
        (11, Some(10)),
        (12, Some(11)),
        (13, Some(10)),
        (20, None),
    ];
    let order = build_process_tree_order(10, &procs);
    assert_eq!(order.len(), 4);
    assert_eq!(order.last(), Some(&10));
    let pos = |pid: u32| order.iter().position(|p| *p == pid).unwrap();
    assert!(pos(12) < pos(11));
    assert!(pos(11) < pos(10));
    assert!(pos(13) < pos(10));
    assert!(!order.contains(&20));
}

#[test]
fn tree_order_survives_cycles_and_self_parents() {
    let procs = [(1, Some(1)), (2, Some(3)), (3, Some(2)), (4, Some(1))];
    assert_eq!(build_process_tree_order(1, &procs), vec![4, 1]);
}

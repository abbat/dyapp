use super::*;

#[test]
fn production_weights_apply_each_health_guard_at_its_boundary() {
    let now = Instant::now();
    let mut policy = Policy::new(0xd17);
    let candidate = register(&mut policy, 1, "one");
    observe(&mut policy, candidate, 1, 100, now);
    for (confidence, degraded, zero_yield, open, expected) in [
        (0, false, 0, false, 1.0),
        (1, false, 0, false, 1.0),
        (2, false, 0, false, 1.0),
        (3, false, 0, false, 4.0),
        (4, false, 0, false, 4.0),
        (3, true, 0, false, 1.0),
        (4, true, 0, false, 1.0),
        (3, false, 2, false, 4.0),
        (3, false, 3, false, 1.0),
        (3, false, 4, false, 1.0),
        (3, false, 0, true, 1.0),
        (4, false, 0, true, 1.0),
    ] {
        let node = policy.nodes.get_mut(&candidate).unwrap();
        node.confidence = confidence;
        node.degraded = degraded;
        node.zero_yield = zero_yield;
        node.open_until = open.then_some(now);
        let weight = policy.weights(&[candidate]).into_iter().next().unwrap();
        assert!(
            (weight - expected).abs() < f64::EPSILON,
            "{confidence}/{degraded}/{zero_yield}/{open}: {weight} != {expected}"
        );
    }
}

#[test]
fn confident_weights_use_the_pool_median_and_each_node_cost() {
    let mut policy = Policy::new(0xd17);
    let pool = [1, 2, 3].map(|id| register(&mut policy, id, "pool"));
    for (peer, seconds) in pool.iter().zip([1, 2, 4]) {
        let node = policy.nodes.get_mut(peer).unwrap();
        node.confidence = 3;
        node.costs.push_back(Duration::from_secs(seconds));
    }

    assert_eq!(policy.weights(&pool), vec![4.0, 4.0, 2.0]);
}

#[test]
fn exploration_rate_changes_only_below_the_operation_pool_target() {
    let now = Instant::now();
    for (operation, target) in [(Operation::Search, 3_u8), (Operation::Media, 2)] {
        for incumbents in [target - 1, target] {
            let mut policy = Policy::new(0xd17);
            for id in 1..=incumbents {
                let registered = register(&mut policy, id, "incumbent");
                policy.nodes.get_mut(&registered).unwrap().incumbent = true;
            }
            let outside = register(&mut policy, target + 1, "outside");
            // A probationary candidate stays outside a nonempty pool until explored.
            policy.nodes.get_mut(&outside).unwrap().probation = true;
            assert_eq!(
                policy.pool(operation, None, now).len(),
                usize::from(incumbents)
            );
            let explores = incumbents < target;
            for _ in 1..10 {
                let selected = policy.select(operation, 1, now);
                assert_eq!(selected.len(), 1);
                assert!(!selected.contains(&outside));
            }
            let selected = policy.select(operation, 1, now);
            assert_eq!(selected.len(), 1);
            assert_eq!(selected.contains(&outside), explores);
            assert_eq!(policy.exploration_count(), u64::from(explores));
        }
    }
}

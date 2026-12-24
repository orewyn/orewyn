//! Property tests of the pure merge rules: no plugin runtime needed.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::kernel::merge_common;

use merge_common::{entries, entry};
use orewyn::kernel::events::merge::{
    SetOp, Step, ValueOp, VetoOp, pipeline, set_ops, to_int, value, veto,
};
use proptest::prelude::*;

fn veto_op() -> impl Strategy<Value = VetoOp> {
    prop_oneof![Just(VetoOp::Allow), Just(VetoOp::Cancel)]
}

fn value_op() -> impl Strategy<Value = ValueOp<i32>> {
    prop_oneof![
        (0..100).prop_map(ValueOp::Override),
        (0..100).prop_map(ValueOp::Set),
        (-50i32..50).prop_map(|a| ValueOp::Add(f64::from(a))),
        (1i32..4).prop_map(|m| ValueOp::Mul(f64::from(m))),
        (0i32..30, 30i32..90).prop_map(|(a, b)| ValueOp::Clamp(f64::from(a), f64::from(b))),
    ]
}

fn set_op() -> impl Strategy<Value = SetOp<u8>> {
    prop_oneof![
        (0u8..6).prop_map(SetOp::Add),
        (0u8..6).prop_map(SetOp::Remove)
    ]
}

proptest! {
    #[test]
    fn veto_ignores_order(v in entries(veto_op())) {
        let mut rev = v.clone();
        rev.reverse();
        prop_assert_eq!(veto(v).cancelled, veto(rev).cancelled);
    }

    #[test]
    fn value_ignores_order(v in entries(value_op()), base in 0i32..100) {
        let mut rev = v.clone();
        rev.reverse();
        let a = value(base, v, true);
        let b = value(base, rev, true);
        prop_assert_eq!(a.base, b.base);
        prop_assert_eq!(a.modifiers, b.modifiers);
        prop_assert_eq!(a.ranked, b.ranked);
    }

    #[test]
    fn set_ops_ignore_call_order(v in entries(set_op())) {
        let mut rev = v.clone();
        rev.reverse();
        let a = set_ops(vec![9u8], v);
        let b = set_ops(vec![9u8], rev);
        prop_assert_eq!(a.items, b.items);
    }

    #[test]
    fn pipeline_ignores_call_order(v in entries((0u8..3).prop_map(Step))) {
        let mut rev = v.clone();
        rev.reverse();
        let run = |e| pipeline(String::new(), e, |s, t: &u8| format!("{s}{t}")).0;
        prop_assert_eq!(run(v), run(rev));
    }

    #[test]
    fn a_lower_kind_never_changes_what_a_higher_kind_set(
        v in entries(value_op()), extra in 0..100, base in 0i32..100,
    ) {
        let before = value(base, v.clone(), true);
        if before.overridden {
            let mut with = v;
            with.push(entry(0, 0, 99, ValueOp::Set(extra)));
            with.push(entry(0, 0, 98, ValueOp::Add(5.0)));
            let after = value(base, with, true);
            prop_assert_eq!(before.base, after.base);
            prop_assert!(after.overridden);
        }
    }

    #[test]
    fn the_highest_band_wins_in_one_kind(
        vals in prop::collection::vec((0u8..4, 0i32..100), 1..8),
    ) {
        let es: Vec<_> = vals.iter().enumerate()
            .map(|(n, (b, v))| entry(*b, 0, n, ValueOp::Set(*v)))
            .collect();
        let best = vals.iter().map(|(b, _)| b % 4).min().unwrap();
        let r = value(-1, es, false);
        prop_assert!(vals.iter().any(|(b, v)| b % 4 == best && *v == r.base));
    }

    #[test]
    fn remove_wins(v in entries(set_op())) {
        let removed: Vec<u8> = v.iter().filter_map(|e| match e.op {
            SetOp::Remove(t) => Some(t), SetOp::Add(_) => None }).collect();
        let r = set_ops(vec![1, 2, 3], v);
        for t in removed {
            prop_assert!(!r.items.contains(&t));
        }
    }

    #[test]
    fn modify_equals_the_formula(
        base in -1000i32..1000,
        adds in prop::collection::vec(-100i32..100, 0..5),
        muls in prop::collection::vec(1i32..4, 0..4),
        lo in -500i32..0, hi in 0i32..500,
    ) {
        let mut es = Vec::new();
        for (n, a) in adds.iter().enumerate() {
            es.push(entry(2, 0, n, ValueOp::Add(f64::from(*a))));
        }
        for (n, m) in muls.iter().enumerate() {
            es.push(entry(2, 0, 20 + n, ValueOp::Mul(f64::from(*m))));
        }
        es.push(entry(2, 0, 40, ValueOp::Clamp(f64::from(lo), f64::from(hi))));
        let r = value(base, es, true);
        let sum: i32 = base + adds.iter().sum::<i32>();
        let prod: i64 = i64::from(sum) * muls.iter().map(|m| i64::from(*m)).product::<i64>();
        let want = prod.clamp(i64::from(lo), i64::from(hi));
        let got = to_int(r.modifiers.apply(f64::from(base)), i64::MIN, i64::MAX);
        prop_assert_eq!(got, want);
    }
}

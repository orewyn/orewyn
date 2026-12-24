//! Examples of the merge rules from the milestone prompt.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::kernel::merge_common;

use merge_common::entry;
use orewyn::kernel::events::merge::{
    SetOp, ValueOp, ValueResult, VetoOp, set_ops, to_int, value, veto,
};
use orewyn::kernel::events::{Outcome, Why};

#[test]
fn an_admin_allow_removes_lower_cancels_but_not_admin_cancels() {
    let r = veto(vec![
        entry(1, 0, 0, VetoOp::Cancel),
        entry(0, 0, 1, VetoOp::Allow),
    ]);
    assert!(!r.cancelled);
    assert!(
        r.ranked
            .iter()
            .any(|x| x.outcome == Outcome::Lost(Why::Allowed))
    );
    let r = veto(vec![
        entry(0, 0, 0, VetoOp::Cancel),
        entry(0, 0, 1, VetoOp::Allow),
    ]);
    assert!(r.cancelled);
}

#[test]
fn an_allow_outside_admin_does_nothing() {
    let r = veto(vec![
        entry(1, 0, 0, VetoOp::Cancel),
        entry(2, 0, 1, VetoOp::Allow),
    ]);
    assert!(r.cancelled);
}

fn int(r: &ValueResult<i32>) -> i64 {
    to_int(r.modifiers.apply(f64::from(r.base)), 0, i64::from(u32::MAX))
}

#[test]
fn the_modify_examples_of_the_prompt() {
    let es = |extra: Vec<ValueOp<i32>>| {
        let mut v = vec![
            entry(2, 0, 0, ValueOp::Add(5.0)),
            entry(2, 0, 1, ValueOp::Mul(2.0)),
        ];
        for (n, op) in extra.into_iter().enumerate() {
            v.push(entry(3, 0, 10 + n, op));
        }
        v
    };
    assert_eq!(int(&value(20, es(vec![]), true)), 50);
    assert_eq!(
        int(&value(20, es(vec![ValueOp::Clamp(0.0, 40.0)]), true)),
        40
    );
    assert_eq!(int(&value(20, es(vec![ValueOp::Set(10)]), true)), 30);
    let r = value(20, es(vec![ValueOp::Override(7)]), true);
    assert!(r.overridden);
    assert_eq!(r.base, 7);
}

#[test]
fn clamps_intersect_and_an_empty_intersection_takes_the_first() {
    let r = value(
        10,
        vec![
            entry(1, 0, 0, ValueOp::<i32>::Clamp(0.0, 20.0)),
            entry(2, 0, 1, ValueOp::Clamp(10.0, 30.0)),
        ],
        true,
    );
    assert_eq!(r.modifiers.clamp, Some((10.0, 20.0)));
    let r = value(
        10,
        vec![
            entry(1, 0, 0, ValueOp::<i32>::Clamp(0.0, 5.0)),
            entry(2, 0, 1, ValueOp::Clamp(10.0, 30.0)),
        ],
        true,
    );
    assert_eq!(r.modifiers.clamp, Some((0.0, 5.0)));
    assert!(
        r.ranked
            .iter()
            .any(|x| x.outcome == Outcome::Lost(Why::EmptyClamp))
    );
}

#[test]
fn integers_round_toward_zero_and_saturate() {
    assert_eq!(to_int(2.9, 0, 100), 2);
    assert_eq!(to_int(-2.9, -100, 100), -2);
    assert_eq!(to_int(1e30, 0, 100), 100);
    assert_eq!(to_int(-1e30, -5, 100), -5);
    assert_eq!(to_int(f64::NAN, 3, 100), 3);
}

#[test]
fn same_value_is_agreement_and_a_different_band_loses_to_the_higher() {
    let r = value(
        0,
        vec![
            entry(2, 0, 0, ValueOp::Override(5)),
            entry(2, 1, 1, ValueOp::Override(5)),
            entry(3, 0, 2, ValueOp::Override(9)),
        ],
        false,
    );
    assert_eq!(r.base, 5);
    let outs: Vec<_> = r.ranked.iter().map(|x| x.outcome.clone()).collect();
    assert_eq!(
        outs,
        vec![Outcome::Won, Outcome::Agreed, Outcome::Lost(Why::LowerBand)]
    );
}

#[test]
fn the_sample_example_remove_beats_add() {
    let r = set_ops(
        vec![],
        vec![
            entry(2, 0, 0, SetOp::Add("Alice")),
            entry(2, 0, 0, SetOp::Add("Bob")),
            entry(3, 0, 1, SetOp::Remove("Bob")),
        ],
    );
    assert_eq!(r.items, vec!["Alice"]);
}

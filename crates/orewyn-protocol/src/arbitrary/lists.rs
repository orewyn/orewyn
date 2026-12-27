//! Strategies for low-precision vectors, moves and the lists without a
//! count prefix.

use proptest::collection::vec;
use proptest::prelude::*;

use super::TEST_LEN;
use crate::protocol::{
    Chained, Delta, DeltaStep, LpVec3, Masked, MaskedVec, MoveDelta, Movement, Terminated,
};

/// Any low-precision vector, in its canonical wire form.
pub fn lp_vec3() -> impl Strategy<Value = LpVec3> {
    prop_oneof![
        Just(LpVec3::ZERO),
        (any::<u64>(), any::<i32>()).prop_map(|(bits, extra)| LpVec3::from_bits(bits | 1, extra)),
    ]
}

/// Any move: linear, or one to a few steps.
pub fn move_delta() -> impl Strategy<Value = MoveDelta> {
    let delta = || any::<(i16, i16, i16)>().prop_map(|(x, y, z)| Delta { x, y, z });
    let step = (any::<i32>(), delta()).prop_map(|(ticks, delta)| DeltaStep { ticks, delta });
    let movement = prop_oneof![
        delta().prop_map(Movement::Linear),
        (any::<bool>(), vec(step, 1..=TEST_LEN)).prop_map(|(start_immediately, steps)| {
            Movement::Stepped {
                start_immediately,
                steps,
            }
        }),
    ];
    (any::<bool>(), movement).prop_map(|(on_ground, movement)| MoveDelta {
        on_ground,
        movement,
    })
}

/// A few keyed items with keys below `END`.
pub fn terminated<S: Strategy, const END: u8, const MAX: usize>(
    item: S,
) -> impl Strategy<Value = Terminated<S::Value, END, MAX>>
where
    S::Value: std::fmt::Debug,
{
    vec((0..END, item), 0..=TEST_LEN.min(MAX)).prop_filter_map("a valid list", Terminated::new)
}

/// One to a few keyed items with 7-bit keys.
pub fn chained<S: Strategy, const MAX: usize>(
    item: S,
) -> impl Strategy<Value = Chained<S::Value, MAX>>
where
    S::Value: std::fmt::Debug,
{
    vec((0..0x80u8, item), 1..=TEST_LEN.min(MAX)).prop_filter_map("a valid list", Chained::new)
}

/// A few items with the mask of the first; the others with another mask
/// are dropped.
pub fn masked_vec<S: Strategy, const MAX: usize>(
    item: S,
) -> impl Strategy<Value = MaskedVec<S::Value, MAX>>
where
    S::Value: Masked + std::fmt::Debug,
{
    (any::<u8>(), vec(item, 0..=TEST_LEN.min(MAX))).prop_filter_map(
        "a valid list",
        |(empty_mask, items)| {
            let mask = items.first().map_or(empty_mask, Masked::mask);
            let same = items.into_iter().filter(|i| i.mask() == mask).collect();
            MaskedVec::new(mask, same)
        },
    )
}

/// An empty masked list, to stop recursion.
pub fn masked_vec_empty<T: Masked + std::fmt::Debug, const MAX: usize>()
-> impl Strategy<Value = MaskedVec<T, MAX>> {
    any::<u8>().prop_filter_map("a valid list", |mask| MaskedVec::new(mask, Vec::new()))
}

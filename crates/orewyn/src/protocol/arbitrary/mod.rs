//! proptest strategies for the hand-written protocol types. The generated
//! code builds packet strategies from these.

mod lists;

pub use lists::{chained, lp_vec3, masked_vec, masked_vec_empty, move_delta, terminated};

use proptest::collection::vec;
use proptest::prelude::*;

use crate::protocol::nbt::{Nbt, NbtCompound, NbtList, OptionalNbt};
use crate::protocol::text::{JsonText, TextComponent};
use crate::protocol::types::{
    BitSet, BoundedString, FixedBitSet, Identifier, Position, PrefixedBytes, PrefixedVec, RestBytes,
};
use crate::protocol::{Angle, VarInt, VarLong};

/// Most elements a generated collection has in tests, to keep them fast.
pub const TEST_LEN: usize = 4;

/// Any `f32` except NaN, which is not equal to itself.
pub fn f32_any() -> impl Strategy<Value = f32> {
    any::<f32>().prop_filter("not NaN", |f| !f.is_nan())
}

/// Any `f64` except NaN.
pub fn f64_any() -> impl Strategy<Value = f64> {
    any::<f64>().prop_filter("not NaN", |f| !f.is_nan())
}

/// Any VarInt.
pub fn varint() -> impl Strategy<Value = VarInt> {
    any::<i32>().prop_map(VarInt)
}

/// Any VarLong.
pub fn varlong() -> impl Strategy<Value = VarLong> {
    any::<i64>().prop_map(VarLong)
}

/// Any UUID.
pub fn uuid() -> impl Strategy<Value = uuid::Uuid> {
    any::<u128>().prop_map(uuid::Uuid::from_u128)
}

/// Any angle.
pub fn angle() -> impl Strategy<Value = Angle> {
    any::<u8>().prop_map(Angle)
}

/// A string of up to `MAX` UTF-16 units (and at most a few characters).
pub fn bounded_string<const MAX: usize>() -> impl Strategy<Value = BoundedString<MAX>> {
    vec(any::<char>(), 0..=(MAX / 2).min(12))
        .prop_map(|chars| BoundedString::truncated(&chars.into_iter().collect::<String>()))
}

/// A valid identifier.
pub fn identifier() -> impl Strategy<Value = Identifier> {
    ("[a-z0-9_.-]{1,8}", "[a-z0-9_./-]{0,12}").prop_filter_map("valid identifier", |(ns, path)| {
        Identifier::new(&format!("{ns}:{path}")).ok()
    })
}

/// A list of up to [`TEST_LEN`] elements.
pub fn prefixed_vec<S: Strategy, const MAX: usize>(
    element: S,
) -> impl Strategy<Value = PrefixedVec<S::Value, MAX>>
where
    S::Value: std::fmt::Debug,
{
    vec(element, 0..=TEST_LEN.min(MAX))
        .prop_filter_map("within bounds", |v| PrefixedVec::new(v).ok())
}

/// A fixed-size array.
pub fn fixed_array<S: Strategy, const N: usize>(element: S) -> impl Strategy<Value = [S::Value; N]>
where
    S::Value: std::fmt::Debug,
{
    vec(element, N).prop_filter_map("exact length", |v| v.try_into().ok())
}

/// Up to 64 bytes, within `MAX`.
pub fn prefixed_bytes<const MAX: usize>() -> impl Strategy<Value = PrefixedBytes<MAX>> {
    vec(any::<u8>(), 0..=MAX.min(64))
        .prop_filter_map("within bounds", |v| PrefixedBytes::new(v).ok())
}

/// Up to 64 bytes, within `MAX`.
pub fn rest_bytes<const MAX: usize>() -> impl Strategy<Value = RestBytes<MAX>> {
    vec(any::<u8>(), 0..=MAX.min(64)).prop_filter_map("within bounds", |v| RestBytes::new(v).ok())
}

/// Any valid position.
pub fn position() -> impl Strategy<Value = Position> {
    let xz = Position::XZ_RANGE.0..=Position::XZ_RANGE.1;
    (xz.clone(), Position::Y_RANGE.0..=Position::Y_RANGE.1, xz)
        .prop_filter_map("in range", |(x, y, z)| Position::new(x, y, z).ok())
}

/// A bit set of up to 4 longs.
pub fn bitset() -> impl Strategy<Value = BitSet> {
    vec(any::<u8>(), 0..=TEST_LEN).prop_filter_map("within bounds", |v| BitSet::from_bytes(v).ok())
}

/// A fixed bit set.
pub fn fixed_bitset<const BYTES: usize>() -> impl Strategy<Value = FixedBitSet<BYTES>> {
    vec(any::<u8>(), BYTES).prop_filter_map("exact length", |v| v.try_into().ok().map(FixedBitSet))
}

/// Short strings for NBT names and values.
fn nbt_string() -> impl Strategy<Value = String> {
    vec(any::<char>(), 0..8).prop_map(|c| c.into_iter().collect())
}

/// Any NBT tag, nested at most 3 levels.
pub fn nbt() -> impl Strategy<Value = Nbt> {
    let leaf = prop_oneof![
        any::<i8>().prop_map(Nbt::Byte),
        any::<i16>().prop_map(Nbt::Short),
        any::<i32>().prop_map(Nbt::Int),
        any::<i64>().prop_map(Nbt::Long),
        any::<f32>().prop_map(Nbt::Float),
        any::<f64>().prop_map(Nbt::Double),
        vec(any::<i8>(), 0..8).prop_map(Nbt::ByteArray),
        nbt_string().prop_map(Nbt::String),
        vec(any::<i32>(), 0..4).prop_map(Nbt::IntArray),
        vec(any::<i64>(), 0..4).prop_map(Nbt::LongArray),
    ];
    leaf.prop_recursive(3, 24, 4, |inner| {
        prop_oneof![
            // A list repeats one generated tag kind, so every item has one type.
            (inner.clone(), 0..4usize).prop_filter_map("one type", |(item, n)| {
                NbtList::new(vec![item; n]).ok().map(Nbt::List)
            }),
            vec((nbt_string(), inner), 0..4).prop_map(|entries| {
                let mut c = NbtCompound::new();
                for (name, value) in entries {
                    c.insert(name, value);
                }
                Nbt::Compound(c)
            }),
        ]
    })
}

/// Any NBT compound.
pub fn nbt_compound() -> impl Strategy<Value = NbtCompound> {
    nbt().prop_map(|n| match n {
        Nbt::Compound(c) => c,
        other => NbtCompound::new().with("value", other),
    })
}

/// Optional NBT.
pub fn optional_nbt() -> impl Strategy<Value = OptionalNbt> {
    proptest::option::of(nbt()).prop_map(OptionalNbt)
}

/// A text component: plain, or a compound.
pub fn text_component() -> impl Strategy<Value = TextComponent> {
    prop_oneof![
        nbt_string().prop_map(TextComponent::plain),
        (nbt_string(), "[a-z_]{1,8}").prop_map(|(t, c)| TextComponent::colored(t, &c)),
    ]
}

/// A small JSON document.
pub fn json_text<const MAX: usize>() -> impl Strategy<Value = JsonText<MAX>> {
    nbt_string().prop_filter_map("within bounds", |s| {
        JsonText::from_value(&serde_json::json!({ "text": s })).ok()
    })
}

/// How deep generated values nest before collections are left empty.
pub const MAX_DEPTH: u32 = 3;

/// An ID or an inline value.
pub fn id_or<S: Strategy + 'static>(
    inline: S,
) -> impl Strategy<Value = crate::protocol::IdOr<S::Value>>
where
    S::Value: Clone + std::fmt::Debug,
{
    prop_oneof![
        (0..i32::MAX).prop_map(crate::protocol::IdOr::Id),
        inline.prop_map(crate::protocol::IdOr::Inline)
    ]
}

/// One of two values.
pub fn either<A: Strategy + 'static, B: Strategy + 'static>(
    a: A,
    b: B,
) -> impl Strategy<Value = crate::protocol::Either<A::Value, B::Value>>
where
    A::Value: Clone + std::fmt::Debug,
    B::Value: Clone + std::fmt::Debug,
{
    prop_oneof![
        a.prop_map(crate::protocol::Either::Left),
        b.prop_map(crate::protocol::Either::Right)
    ]
}

/// A tag or a few IDs.
pub fn id_set() -> impl Strategy<Value = crate::protocol::IdSet> {
    prop_oneof![
        identifier().prop_map(crate::protocol::IdSet::Tag),
        vec(any::<i32>(), 0..=TEST_LEN).prop_map(crate::protocol::IdSet::Ids)
    ]
}

/// A small patch.
pub fn patch<A: Strategy, R: Strategy>(
    added: A,
    removed: R,
) -> impl Strategy<Value = crate::protocol::Patch<A::Value, R::Value>>
where
    A::Value: std::fmt::Debug,
    R::Value: std::fmt::Debug,
{
    (vec(added, 0..=TEST_LEN), vec(removed, 0..=TEST_LEN))
        .prop_map(|(added, removed)| crate::protocol::Patch { added, removed })
}

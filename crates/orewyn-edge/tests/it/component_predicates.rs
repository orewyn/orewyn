//! Item predicates nested in item predicates, which `lock`, `can_break` and `can_place_on` can.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use orewyn_model::model::item::ComponentRules;
use orewyn_protocol::{Nbt, NbtCompound};

use crate::components::codec;

/// Deep enough that a check which doubles with each level never ends, and shallow enough for
/// the stack of a test thread in a debug build.
const LEVELS: usize = 24;

fn nested(name: &str, innermost: Nbt) -> Nbt {
    (0..LEVELS).fold(innermost, |inner, _| {
        let components = NbtCompound::new().with(name, inner);
        Nbt::Compound(NbtCompound::new().with("components", Nbt::Compound(components)))
    })
}

#[test]
fn deeply_nested_predicates_are_checked_at_once() {
    let codec = codec();
    let empty = || Nbt::Compound(NbtCompound::new());
    for name in [
        "minecraft:lock",
        "minecraft:can_break",
        "minecraft:can_place_on",
    ] {
        assert!(codec.read(name, &nested(name, empty())).is_ok(), "{name}");
        // The innermost value is still checked.
        assert!(
            codec.read(name, &nested(name, Nbt::Int(1))).is_err(),
            "{name}"
        );
    }
}

#[test]
fn a_predicate_cannot_ask_for_a_component_that_is_never_saved() {
    let codec = codec();
    let components = NbtCompound::new().with("minecraft:map_post_processing", Nbt::Int(0));
    let predicate = Nbt::Compound(NbtCompound::new().with("components", Nbt::Compound(components)));
    for name in ["minecraft:lock", "minecraft:can_break"] {
        assert!(codec.read(name, &predicate).is_err(), "{name}");
    }
}

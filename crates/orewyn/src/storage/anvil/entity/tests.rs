//! Round trips of entity NBT in the shapes that vanilla 26.4.1 writes.
#![allow(clippy::unwrap_used, clippy::panic, reason = "tests")]

mod files;
mod shapes;

use crate::protocol::{Nbt, NbtCompound};

use super::{Entity, Family};

#[path = "../../../../tests/it/storage/common/canonical.rs"]
mod canonical;

/// Decodes and encodes, and checks that nothing changed.
fn round_trip(nbt: &NbtCompound) -> Entity {
    let entity = Entity::decode(nbt);
    assert_eq!(
        canonical::compound(&entity.encode()),
        canonical::compound(nbt)
    );
    entity
}

fn extra_names(entity: &Entity) -> Vec<&str> {
    entity.extra.iter().map(|(n, _)| n).collect()
}

#[test]
fn every_family_is_typed_and_round_trips() {
    for (nbt, check) in shapes::all() {
        let entity = round_trip(&nbt);
        assert!(check(&entity.family), "{:?}", entity.id);
        assert_eq!(extra_names(&entity), Vec::<&str>::new(), "{:?}", entity.id);
        assert!(entity.base.pos.is_some(), "{:?}", entity.id);
    }
}

#[test]
fn unknown_entities_and_fields_are_kept() {
    let nbt = shapes::base("somemod:golem")
        .with("Health", Nbt::Float(3.5))
        .with("Brain", Nbt::Compound(NbtCompound::new()));
    let entity = round_trip(&nbt);
    assert_eq!(entity.family, Family::Other);
    assert_eq!(extra_names(&entity), ["Health", "Brain"]);
    assert_eq!(entity.base.pos, Some([1.5, -60.0, 2.5]));
}

#[test]
fn a_known_name_with_another_type_is_kept_as_it_was() {
    let nbt = shapes::base("minecraft:item")
        .with("Age", Nbt::Int(70_000))
        .with("Silent", Nbt::Byte(2))
        .with(
            "Tags",
            Nbt::List(crate::protocol::NbtList::new(Vec::new()).unwrap()),
        )
        .with("Passengers", Nbt::String("none".into()));
    let entity = round_trip(&nbt);
    let mut kept = extra_names(&entity);
    kept.sort_unstable();
    assert_eq!(kept, ["Age", "Passengers", "Silent", "Tags"]);
    let Family::Item(item) = entity.family else {
        panic!("not an item")
    };
    assert_eq!(item.age, None);
}

#[test]
fn a_set_field_replaces_the_same_name_in_extra() {
    let nbt = shapes::base("minecraft:item").with("Age", Nbt::Int(70_000));
    let mut entity = Entity::decode(&nbt);
    let Family::Item(item) = &mut entity.family else {
        panic!("not an item")
    };
    item.age = Some(5);
    assert_eq!(entity.encode().get("Age"), Some(&Nbt::Short(5)));
}

#[test]
fn a_missing_namespace_is_minecraft_and_another_namespace_is_not() {
    let plain = Entity::decode(&shapes::base("interaction"));
    assert!(matches!(plain.family, Family::Interaction(_)));
    let other = Entity::decode(&shapes::base("mod:interaction"));
    assert_eq!(other.family, Family::Other);
}

#[test]
fn riders_nest() {
    let mut nbt = shapes::base("minecraft:item_display");
    // Deeper than any vehicle stack, within the 512 levels NBT allows.
    for _ in 0..200 {
        let riders = vec![Nbt::Compound(nbt)];
        let riders = crate::protocol::NbtList::new(riders).unwrap();
        nbt = shapes::base("minecraft:pig").with("Passengers", Nbt::List(riders));
    }
    let entity = round_trip(&nbt);
    let mut deepest = &entity;
    let mut depth = 0;
    while let Some(rider) = deepest.passengers.first() {
        deepest = rider;
        depth += 1;
    }
    assert_eq!(depth, 200);
    assert!(matches!(deepest.family, Family::ItemDisplay(_)));
}

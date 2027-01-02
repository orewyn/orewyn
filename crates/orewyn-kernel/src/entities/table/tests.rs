use std::collections::BTreeMap;

use orewyn_shared::world::physics::Aabb;
use uuid::Uuid;

use super::{Entity, Role, Table, Tables};
use crate::kernel::entities::parts::Natural;
use crate::kernel::entity_tracking::EntityKind;
use crate::kernel::split::{Part, Split};
use crate::kernel::store::EntityId;
use crate::model::MetadataValue;

fn entity(name: &str) -> Entity {
    let kind = EntityKind::by_name(name).unwrap_or(EntityKind(u16::MAX));
    Entity::new("world".to_owned(), Uuid::nil(), kind, [0.0; 3])
}

#[test]
fn a_role_gained_or_lost_is_answered_in_the_order_of_ids() {
    let mut table = Table::default();
    table.insert(EntityId(3), entity("zombie"));
    table.insert(EntityId(1), entity("zombie"));
    table.insert(EntityId(2), entity("item"));
    assert_eq!(table.with(Role::Living), [EntityId(1), EntityId(3)]);
    assert!(table.with(Role::Leashed).is_empty());
    for (_, e) in &mut table {
        e.leash = Some(EntityId(9));
    }
    assert_eq!(table.with(Role::Leashed).len(), 3);
    if let Some(e) = table.get_mut(&EntityId(3)) {
        e.living = None;
    }
    assert_eq!(table.peek(Role::Living), [EntityId(1)]);
    assert_eq!(table.with(Role::Living), [EntityId(1)]);
    table.remove(&EntityId(1));
    assert!(table.with(Role::Living).is_empty());
    assert_eq!(table.with(Role::Leashed), [EntityId(2), EntityId(3)]);
}

fn in_world(world: &str) -> Entity {
    let mut e = entity("zombie");
    e.set_world(world);
    e
}

#[test]
fn a_world_is_visited_on_its_own_and_all_worlds_by_name_then_id() {
    let mut tables = Tables::default();
    tables.insert(EntityId(1), in_world("b"));
    tables.insert(EntityId(2), in_world("a"));
    tables.insert(EntityId(3), in_world("b"));
    let ids = |tables: &Tables| tables.iter().map(|(&id, _)| id.0).collect::<Vec<_>>();
    assert_eq!(ids(&tables), [2, 1, 3]);
    assert_eq!(
        tables.with_in("b", Role::Living),
        [EntityId(1), EntityId(3)]
    );
    tables.move_to(EntityId(1), "a");
    assert_eq!(ids(&tables), [1, 2, 3]);
    assert_eq!(
        tables.get(&EntityId(1)).map(|e| e.world().as_str()),
        Some("a")
    );
    assert_eq!(tables.of("b").count(), 1);
    tables.remove(&EntityId(3));
    tables.forget("b");
    // What left with a world that is gone is still told to whoever publishes it.
    assert!(tables.take_changed().contains(&EntityId(3)));
    tables.insert(EntityId(4), in_world("c"));
    assert_eq!(ids(&tables), [1, 2, 4]);
}

/// A table is handed out and taken back with its rows where they were, so that it costs the
/// same for 10 entities and for 10,000.
#[test]
fn taking_a_table_out_and_putting_it_back_moves_no_row() {
    for count in [10, 10_000] {
        let mut tables = Tables::default();
        for id in 0..count {
            tables.insert(EntityId(id), in_world("a"));
        }
        let addresses =
            |tables: &Tables| tables.values().map(std::ptr::from_ref).collect::<Vec<_>>();
        let before = addresses(&tables);
        let part = Part::new(["a".to_owned()].into(), &BTreeMap::new(), 0, 1);
        let away = tables.split(&part);
        assert!(tables.get(&EntityId(0)).is_none());
        tables.join(away);
        assert_eq!(addresses(&tables), before);
        assert!(tables.get(&EntityId(0)).is_some());
    }
}

fn at(position: [f64; 3], name: &str) -> Entity {
    let mut e = entity(name);
    e.position = position;
    e
}

/// A debug build also compares each answer with a read of the whole table.
#[test]
fn a_box_query_finds_what_reaches_in_over_a_border_and_what_moved() {
    let mut table = Table::default();
    // Its box reaches from x 16.2 back to 15.9, into the section before its own.
    table.insert(EntityId(3), at([16.2, 0.0, 0.0], "zombie"));
    table.insert(EntityId(1), at([100.0, 0.0, 0.0], "zombie"));
    table.insert(EntityId(2), at([8.0, -1.0, 0.0], "item"));
    // Too large for the grid: a dragon is 16 blocks wide.
    table.insert(EntityId(4), at([23.0, 0.0, 0.0], "ender_dragon"));
    let area = Aabb {
        min: [0.0, 0.0, -1.0].into(),
        max: [15.95, 1.0, 1.0].into(),
    };
    assert_eq!(table.near(&area), [EntityId(2), EntityId(3), EntityId(4)]);
    if let Some(e) = table.get_mut(&EntityId(1)) {
        e.position = [1.0, 0.0, 0.0];
    }
    if let Some(e) = table.get_mut(&EntityId(3)) {
        e.position = [40.0, 0.0, 0.0];
    }
    table.remove(&EntityId(4));
    assert_eq!(table.near(&area), [EntityId(1), EntityId(2)]);
}

/// Steps test boxes of their own, which are larger than the one that `near` tests: that of
/// the grown type for a baby, that of the spawn, a ray's, and a shulker's that is open.
#[test]
fn a_close_query_finds_every_box_that_a_step_takes_an_entity_to_have() {
    let mut table = Table::default();
    let mut baby = at([1.4, 0.0, 0.5], "cow");
    baby.life.age = -100;
    table.insert(EntityId(1), baby);
    let mut spawned = at([7.0, 0.0, 0.5], "zombie");
    spawned.natural = Some(Natural {
        width: 13.0,
        height: 1.0,
        category: None,
        age: 0,
        idle: 0,
    });
    table.insert(EntityId(2), spawned);
    let mut wide = at([0.5, -30.0, 20.0], "interaction");
    wide.metadata = vec![
        (8, MetadataValue::Float(40.0)),
        (9, MetadataValue::Float(31.0)),
    ];
    table.insert(EntityId(3), wide);
    let mut open = at([0.5, 1.5, 0.5], "shulker");
    open.metadata = vec![
        (16, MetadataValue::Direction(1)),
        (17, MetadataValue::Byte(100)),
    ];
    table.insert(EntityId(4), open);
    table.insert(EntityId(5), at([60.0, 0.0, 0.5], "cow"));
    let block = Aabb::of_block([0, 0, 0].into());
    let found = [1, 2, 3, 4].map(EntityId);
    assert_eq!(table.close(&block), found);
    if let Some(e) = table.get_mut(&EntityId(5)) {
        e.position = [0.5, 0.0, 0.5];
    }
    if let Some(e) = table.get_mut(&EntityId(4)) {
        e.metadata.clear();
        e.position = [60.0, 0.0, 0.5];
    }
    assert_eq!(table.close(&block), [1, 2, 3, 5].map(EntityId));
}

/// A storm asks for a whole column: the box may have no top.
#[test]
fn a_close_query_takes_a_box_without_a_top() {
    let mut table = Table::default();
    table.insert(EntityId(1), at([0.5, 5000.0, 0.5], "phantom"));
    table.insert(EntityId(2), at([0.5, -50.0, 0.5], "zombie"));
    let column = Aabb {
        min: [0.0, 0.0, 0.0].into(),
        max: [1.0, f64::INFINITY, 1.0].into(),
    };
    assert_eq!(table.close(&column), [EntityId(1)]);
}

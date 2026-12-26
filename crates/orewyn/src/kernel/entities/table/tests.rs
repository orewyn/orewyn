use uuid::Uuid;

use super::{Entity, Role, Table, Tables};
use crate::kernel::entity_tracking::EntityKind;
use crate::kernel::store::EntityId;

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
        let table = tables.take("a");
        assert!(tables.get(&EntityId(0)).is_none());
        tables.put("a", table);
        assert_eq!(addresses(&tables), before);
        assert!(tables.get(&EntityId(0)).is_some());
    }
}

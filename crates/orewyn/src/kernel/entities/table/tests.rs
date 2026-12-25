use uuid::Uuid;

use super::{Role, Table};
use crate::kernel::entities::Entity;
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
    for e in table.values_mut() {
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

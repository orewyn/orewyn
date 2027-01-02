//! The tables that are keyed by entity.

use std::collections::BTreeSet;

use orewyn_shared::world::mobs::{MobAction, MobMind, MobSenses, MobWorld};
use uuid::Uuid;

use super::{members, round_trip};
use crate::kernel::entities::{Entities, Entity};
use crate::kernel::entity_tracking::EntityKind;
use crate::kernel::split::{Part, Split};
use crate::kernel::store::EntityId;
use crate::kernel::worlds::EntityKey;

/// A mob in world `a`, one in `b`, and one that is gone.
const MOB_A: EntityId = EntityId(11);
const MOB_B: EntityId = EntityId(12);
const GONE: EntityId = EntityId(13);

#[derive(Debug)]
struct Mind;

impl MobMind for Mind {
    fn tick(&mut self, _: MobSenses<'_>, _: &mut dyn MobWorld) -> MobAction {
        MobAction::facing(0.0)
    }
}

fn zombie(world: &str, uuid: u128) -> Entity {
    let kind = EntityKind::by_name("zombie").unwrap_or(EntityKind(u16::MAX));
    let uuid = Uuid::from_u128(uuid);
    Entity::new(world.to_owned(), uuid, kind, [0.0; 3])
}

fn key(world: &str) -> EntityKey {
    EntityKey {
        plugin: "p".to_owned(),
        world: world.to_owned(),
        number: 1,
    }
}

fn entities() -> Entities {
    let mut all = Entities::default();
    for (id, world) in [(MOB_A, "a"), (MOB_B, "b")] {
        all.add(id, zombie(world, u128::from(id.0)));
        all.owned.insert(key(world), id);
        if let Some(mut minds) = all.all.minds_of(world) {
            minds.insert(id, Box::new(Mind));
        }
    }
    for id in [MOB_A, MOB_B, GONE] {
        all.tags.add(id, "t");
        all.knots.insert(id);
        all.shots.insert(id, 1);
        all.rides_changed.push(id);
    }
    all
}

/// The part of `world`, which holds its entities as [`crate::kernel::tick::State`] splits them.
fn part_of(world: &str, index: u64, all: &mut Entities) -> Part {
    let mut part = Part::new(BTreeSet::from([world.to_owned()]), &members(), index, 2);
    part.entities = all.all.split(&part);
    part
}

fn split_off(all: &mut Entities, world: &str, index: u64) -> Entities {
    let mut part = part_of(world, index, all);
    let mut out = all.split(&part);
    out.all = std::mem::take(&mut part.entities);
    out
}

#[test]
fn a_part_takes_the_rows_of_its_entities_and_leaves_those_that_are_gone() {
    let mut whole = entities();
    let a = split_off(&mut whole, "a", 0);
    let uuid = |id: EntityId| Uuid::from_u128(u128::from(id.0));
    assert_eq!(a.find(uuid(MOB_A)).map(|(id, _)| id), Some(MOB_A));
    assert!(a.find(uuid(MOB_B)).is_none());
    assert!(whole.find(uuid(MOB_A)).is_none());
    assert_eq!(a.owned.get(&key("a")), Some(&MOB_A));
    assert_eq!(a.tags.saved(MOB_A), ["t"]);
    assert!(a.tags.saved(MOB_B).is_empty());
    assert_eq!(a.knots, BTreeSet::from([MOB_A]));
    assert_eq!(a.rides_changed, [MOB_A]);
    assert_eq!(whole.knots, BTreeSet::from([MOB_B, GONE]));
    assert!(a.all.minds_of("a").is_some_and(|m| m.contains_key(&MOB_A)));
}

#[test]
fn the_entities_come_back_equal_in_either_order() {
    let put_together = |order: [&str; 2]| {
        let mut whole = entities();
        let parts = [
            split_off(&mut whole, order[0], 0),
            split_off(&mut whole, order[1], 1),
        ];
        for part in parts {
            whole.join(part);
        }
        whole.rides_changed.sort_unstable();
        format!("{whole:?}")
    };
    let before = format!("{:?}", entities());
    assert_eq!(put_together(["a", "b"]), before);
    assert_eq!(put_together(["b", "a"]), before);
}

#[test]
fn what_a_part_spawns_and_removes_is_found_after_the_join() {
    let mut whole = entities();
    let mut a = split_off(&mut whole, "a", 0);
    let new = EntityId(20);
    a.add(new, zombie("a", 20));
    a.all.remove(&MOB_A);
    assert!(a.all.get(&new).is_some());
    assert!(a.all.get(&MOB_A).is_none());
    whole.join(a);
    assert!(whole.all.get(&new).is_some());
    assert!(whole.all.get(&MOB_A).is_none());
    assert_eq!(whole.find(Uuid::from_u128(20)).map(|(id, _)| id), Some(new));
    assert!(whole.find(Uuid::from_u128(11)).is_none());
}

#[test]
fn a_mob_takes_its_mind_to_another_world() {
    let mut all = entities();
    all.move_to(MOB_A, "b");
    assert!(
        all.all
            .minds_of("b")
            .is_some_and(|m| m.contains_key(&MOB_A))
    );
    assert!(all.all.minds_of("a").is_some_and(|m| m.is_empty()));
}

#[test]
fn the_other_tables_keyed_by_entity_come_back_equal() {
    use crate::kernel::lightning::Lightning;
    use crate::kernel::npcs::Npcs;
    use crate::kernel::projectiles::Projectiles;
    use crate::kernel::tracking::Tracking;

    for order in [["a", "b"], ["b", "a"]] {
        let projectiles = format!("{:?}", Projectiles::default());
        assert_eq!(round_trip(Projectiles::default(), order), projectiles);
        let lightning = format!("{:?}", Lightning::default());
        assert_eq!(round_trip(Lightning::default(), order), lightning);
        let npcs = format!("{:?}", Npcs::default());
        assert_eq!(round_trip(Npcs::default(), order), npcs);
        let mut tracking = Tracking::default();
        for (world, id) in [("a", MOB_A), ("b", MOB_B)] {
            tracking.status(world.to_owned(), id, 1);
            tracking
                .profiles
                .set_nickname(id, Some(("p", "n".to_owned())));
        }
        let mut again = tracking.split(&part_of("a", 0, &mut Entities::default()));
        assert!(
            again.profiles.nickname(MOB_A).is_none(),
            "no entity of the part"
        );
        tracking.join(std::mem::take(&mut again));
        assert_eq!(tracking.profiles.nickname(MOB_B), Some("n"));
    }
}

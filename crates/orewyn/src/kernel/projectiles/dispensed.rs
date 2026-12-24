//! A shot out of a dispenser, as vanilla's `ShootProjectileDispenseBehavior`.

use orewyn_shared::world::behaviour::{Pos, Side};
use orewyn_shared::world::ticks::TickRandom;
use uuid::Uuid;

use super::launch::{SCATTER, narrow, unit};
use super::{Arrow, Enchanted, Flight, Shot, Thrown};
use crate::kernel::entities::{Entity, SPAWNED};
use crate::kernel::entity_tracking::EntityKind;
use crate::kernel::tick::State;
use crate::model::item::ItemStack;
use crate::model::{MetadataValue, SoundCategory};

/// The metadata index of the item that a thrown thing shows.
const ITEM: u8 = 8;
/// Vanilla's speed and scatter of a dispensed projectile.
const POWER: f64 = 1.1;
const UNCERTAINTY: f64 = 6.0;
/// How far from the middle of the dispenser it starts, and how much higher.
const AHEAD: f64 = 0.7;
const RAISED: f64 = 0.1;
/// Keeps the random source of these shots apart from that of throws.
const SALT: u64 = 0xD161;

impl State {
    /// Shoots what `stack` is out of the front of the dispenser at `pos`.
    ///
    /// `ponytail:` a tipped or spectral arrow gives no effect, an ice ball hurts like a
    /// snowball and a blue or brown egg hatches a plain chicken. Upgrade path: the effects of
    /// projectiles (issue 680).
    pub(crate) fn dispense_shot(
        &mut self,
        world: &str,
        pos: Pos,
        facing: Side,
        stack: &ItemStack,
    ) -> bool {
        let Some(name) = stack.kind.name.strip_prefix("minecraft:") else {
            return false;
        };
        let (kind, entity_name) = match name {
            "arrow" | "tipped_arrow" => (Thrown::Arrow, "arrow"),
            "spectral_arrow" => (Thrown::Arrow, name),
            "snowball" | "ice_ball" => (Thrown::Snowball, name),
            _ => (Thrown::Egg, "egg"),
        };
        let Some(entity_kind) = EntityKind::by_name(entity_name) else {
            return false;
        };
        self.projectiles.made += 1;
        let made = self.projectiles.made;
        let mut random = TickRandom::new(&[self.tick, SALT, made]);
        let [x, y, z] = pos;
        let step = facing.from([0; 3]).map(f64::from);
        let middle = [f64::from(x) + 0.5, f64::from(y) + 0.5, f64::from(z) + 0.5];
        let mut start = [0, 1, 2].map(|i| middle[i] + AHEAD * step[i]);
        start[1] += RAISED;
        let spread = SCATTER * UNCERTAINTY;
        let velocity = step.map(|v| (v + spread * (unit(&mut random) - unit(&mut random))) * POWER);

        let hash = crate::model::hash_bytes(world.as_bytes()) ^ SALT;
        let uuid = Uuid::from_u64_pair(hash, made);
        let mut entity = Entity::new(world.to_owned(), uuid, entity_kind, start);
        entity.velocity = velocity;
        entity.rotation = super::step::facing(velocity);
        let mut one = stack.clone();
        one.count = 1;
        let arrow = (kind == Thrown::Arrow).then(|| Arrow {
            item: Some(one.clone()),
            critical: false,
            stuck_for: 0,
            shakes: 0,
            spent: false,
            crossbow: false,
            enchanted: Enchanted::default(),
        });
        if arrow.is_none() {
            entity.metadata = vec![(ITEM, MetadataValue::Item(one))];
        }
        let flight = if kind == Thrown::Arrow {
            Flight::arrow(start, velocity)
        } else {
            Flight::thrown(start, velocity)
        };
        entity.shot = Some(Box::new(Shot {
            kind,
            flight,
            owner: None,
            left_owner: true,
            arrow,
            rocket: None,
            potion: None,
        }));
        let id = self.store.spawn();
        self.entities.add(id, entity);
        self.raise_entity(SPAWNED, id);
        let pitch = narrow(1.2);
        let category = SoundCategory::Block;
        let mouth = [0, 1, 2].map(|i| middle[i] + 0.5 * step[i]);
        self.sound_near(
            world,
            mouth,
            "block.dispenser.launch",
            category,
            (1.0, pitch),
        );
        true
    }
}

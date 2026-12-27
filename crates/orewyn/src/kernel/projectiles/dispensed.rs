//! A shot out of a dispenser, as vanilla does.

use orewyn_shared::world::behaviour::{Pos, Side};
use orewyn_shared::world::ticks::TickRandom;

use super::enchanted::{ON_FIRE, SHARED};
use super::launch::{SCATTER, narrow, unit};
<<<<<<< HEAD
use super::{Arrow, Enchanted, Shot, Thrown};
use crate::kernel::EntityId;
use crate::kernel::entities::{Entity, SPAWNED};
=======
use super::spawn::NewShot;
use super::{Arrow, Enchanted, Thrown};
>>>>>>> origin/main
use crate::kernel::entity_tracking::EntityKind;
use crate::kernel::tick::State;
use crate::model::item::ItemStack;
use crate::model::{MetadataValue, SoundCategory};

/// The metadata index of the item that a thrown thing shows.
const ITEM: u8 = 8;
/// Keeps the random source of these shots apart from that of throws.
const SALT: u64 = 0xD161;
/// How far to each side a wind charge strays on each axis.
const WIND_SPREAD: f64 = 0.114_850_000_000_000_01;
/// The speed that a small fireball starts with; it gains more on the way.
const FIREBALL_SPEED: f64 = 0.1;

/// How a kind of projectile leaves a dispenser: vanilla's `data/minecraft/dispense_behavior`.
struct Config {
    /// How far from the middle of the dispenser it starts, and how much higher.
    ahead: f64,
    raised: f64,
    /// Its speed, and how much the way scatters.
    speed: f64,
    scatter: f64,
}

impl Config {
    const fn of(kind: Thrown) -> Self {
        let (ahead, raised, speed, uncertainty) = match kind {
            // The data of a bottle o' enchanting is that of a potion.
            Thrown::SplashPotion | Thrown::LingeringPotion | Thrown::ExperienceBottle => {
                (0.7, 0.1, 1.375, 3.0)
            }
            // Vanilla's wind charge ignores the power and the uncertainty of its data.
            Thrown::WindCharge => (1.0, 0.0, 1.0, 0.0),
            Thrown::Rocket => (0.500_009_999_999_747_4, 0.0, 0.5, 1.0),
            // Vanilla's fire charge ignores the power and the uncertainty of its data too.
            Thrown::SmallFireball => (1.0, 0.0, FIREBALL_SPEED, 0.0),
            _ => (0.7, 0.1, 1.1, 6.0),
        };
        let scatter = match kind {
            Thrown::WindCharge | Thrown::SmallFireball => WIND_SPREAD,
            _ => SCATTER * uncertainty,
        };
        Self {
            ahead,
            raised,
            speed,
            scatter,
        }
    }
}

/// What a dispensed item flies as, with its entity type.
fn shot_of(item: &str) -> Option<(Thrown, &str)> {
    let name = item.strip_prefix("minecraft:")?;
    Some(match name {
        "arrow" | "tipped_arrow" => (Thrown::Arrow, "arrow"),
        "spectral_arrow" => (Thrown::Arrow, name),
        "snowball" | "ice_ball" => (Thrown::Snowball, name),
        "egg" | "blue_egg" | "brown_egg" => (Thrown::Egg, "egg"),
        "splash_potion" => (Thrown::SplashPotion, name),
        "lingering_potion" => (Thrown::LingeringPotion, name),
        "experience_bottle" => (Thrown::ExperienceBottle, name),
        "wind_charge" => (Thrown::WindCharge, name),
        "firework_rocket" => (Thrown::Rocket, name),
        "fire_charge" => (Thrown::SmallFireball, "small_fireball"),
        _ => return None,
    })
}

/// What an item shoots, if it is one that shoots: the kind and the type of its entity.
fn projectile_of(item: &str) -> Option<(Thrown, EntityKind)> {
    let (kind, name) = shot_of(item)?;
    Some((kind, EntityKind::by_name(name)?))
}

/// Whether [`State::plugin_shot`] shoots something for `item`.
pub(crate) fn is_projectile(item: &str) -> bool {
    shot_of(item).is_some()
}

/// The sound of a shot, with its volume and pitch.
fn shot_sound(kind: Thrown, random: &mut TickRandom) -> (&'static str, (f32, f32)) {
    match kind {
        Thrown::WindCharge => {
            let pitch = narrow(unit(random)) / 6.0 + 1.0 / 3.0;
            ("entity.wind_charge.throw", (0.5, pitch))
        }
        Thrown::Rocket => ("entity.firework_rocket.shoot", (1.0, 1.2)),
        Thrown::SmallFireball => {
            let pitch = 1.0 + 0.2 * narrow(unit(random) - unit(random));
            ("entity.blaze.shoot", (2.0, pitch))
        }
        _ => ("block.dispenser.launch", (1.0, 1.2)),
    }
}

impl State {
    /// Shoots what `stack` is out of the front of the dispenser at `pos`.
    ///
    /// `ponytail:` an ice ball hurts like a snowball. Upgrade path: the variants of
    /// projectiles (issue 680).
    pub(crate) fn dispense_shot(
        &mut self,
        world: &str,
        pos: Pos,
        facing: Side,
        stack: &ItemStack,
    ) -> bool {
        let Some((kind, entity_kind)) = projectile_of(&stack.kind.name) else {
            return false;
        };
        let config = Config::of(kind);
        // The one that `add_shot` makes.
        let mut random = TickRandom::new(&[self.tick, SALT, self.projectiles.made + 1]);
        let [x, y, z] = pos;
        let step = facing.from([0; 3]).map(f64::from);
        let middle = [f64::from(x) + 0.5, f64::from(y) + 0.5, f64::from(z) + 0.5];
        let mut start = [0, 1, 2].map(|i| middle[i] + config.ahead * step[i]);
        start[1] += config.raised;
        let mut way = step.map(|v| v + config.scatter * (unit(&mut random) - unit(&mut random)));
        // Vanilla's fireball alone takes the way without its length.
        if kind == Thrown::SmallFireball {
            let length = way.iter().map(|v| v * v).sum::<f64>().sqrt();
            way = way.map(|v| v / length);
        }
        let velocity = way.map(|v| v * config.speed);
        self.add_shot(world, (kind, entity_kind), stack, (start, velocity), None);
        let (name, sound) = shot_sound(kind, &mut random);
        let mouth = [0, 1, 2].map(|i| middle[i] + 0.5 * step[i]);
        self.sound_near(world, mouth, name, SoundCategory::Block, sound);
        if kind == Thrown::Rocket {
            let launch = "entity.firework_rocket.launch";
            self.sound_near(world, start, launch, SoundCategory::Ambient, (3.0, 1.0));
        }
        true
    }

    /// What a plugin shoots: what `item` is, from `start` at `velocity`, by `owner`.
    pub(crate) fn plugin_shot(
        &mut self,
        world: &str,
        start: [f64; 3],
        velocity: [f64; 3],
        item: &ItemStack,
        owner: Option<EntityId>,
    ) {
        if let Some(what) = projectile_of(&item.kind.name) {
            let uuid = self.add_shot(world, what, item, (start, velocity), owner);
            self.plugin_made(uuid);
        }
    }

    fn add_shot(
        &mut self,
        world: &str,
        (kind, entity_kind): (Thrown, EntityKind),
        stack: &ItemStack,
        (start, velocity): ([f64; 3], [f64; 3]),
        owner: Option<EntityId>,
    ) -> Uuid {
        let mut one = stack.clone();
        one.count = 1;
        // A rocket flies the way it is shot, as out of a crossbow.
        let (rocket, mut metadata) = match kind {
            Thrown::Rocket => {
                let (rocket, metadata) = self.angled_rocket(&one);
                (Some(rocket), metadata)
            }
            // A wind charge shows its own look, and a fireball shows a fire charge unless told.
            Thrown::WindCharge | Thrown::Arrow => (None, Vec::new()),
            Thrown::SmallFireball => (None, vec![(SHARED, MetadataValue::Byte(ON_FIRE))]),
            _ => (None, vec![(ITEM, MetadataValue::Item(one.clone()))]),
        };
        let potion = match kind {
            Thrown::SplashPotion | Thrown::LingeringPotion => Some(Box::new(self.potion_of(&one))),
            Thrown::Arrow => {
                let ammo = self.ammo(Some(&one));
                metadata.extend(ammo.metadata());
                ammo.potion
            }
            _ => None,
        };
<<<<<<< HEAD
        self.projectiles.made += 1;
        let made = self.projectiles.made;
        let hash = crate::model::hash_bytes(world.as_bytes()) ^ SALT;
        let id = self.staged.spawn(&mut self.store, world);
        let uuid = self.free_uuid(Uuid::from_u64_pair(hash, made).into_bytes(), id);
        let mut entity = Entity::new(world.to_owned(), uuid, entity_kind, start);
        entity.velocity = velocity;
        entity.rotation = super::step::facing(velocity);
        entity.metadata.append(&mut metadata);
=======
        let config = Config::of(kind);
        let (made, mut random) = self.next_shot(SALT);
        let [x, y, z] = pos;
        let step = facing.from([0; 3]).map(f64::from);
        let middle = [f64::from(x) + 0.5, f64::from(y) + 0.5, f64::from(z) + 0.5];
        let mut start = [0, 1, 2].map(|i| middle[i] + config.ahead * step[i]);
        start[1] += config.raised;
        let mut way = step.map(|v| v + config.scatter * (unit(&mut random) - unit(&mut random)));
        // Vanilla's fireball alone takes the way without its length.
        if kind == Thrown::SmallFireball {
            let length = way.iter().map(|v| v * v).sum::<f64>().sqrt();
            way = way.map(|v| v / length);
        }
        let velocity = way.map(|v| v * config.speed);

>>>>>>> origin/main
        let arrow = (kind == Thrown::Arrow).then(|| Arrow {
            item: Some(one),
            tipped: None,
            critical: false,
            stuck_for: 0,
            shakes: 0,
            spent: false,
            crossbow: false,
            enchanted: Enchanted::default(),
        });
        let new = NewShot {
            kind,
<<<<<<< HEAD
            flight: kind.flight(start, velocity),
            owner,
            thrower: owner.and_then(|id| self.uuid_of(id)),
            left_owner: owner.is_none(),
            gateway: Passage::default(),
            arrow,
            rocket,
            potion,
            wait: super::impact::Wait::default(),
        }));
        self.entities.add(id, entity);
        self.raise_entity(SPAWNED, id);
        uuid
=======
            entity: entity_kind,
            start,
            velocity,
            metadata,
            owner: None,
            thrower: None,
            left_owner: true,
            arrow,
            rocket,
            potion,
        };
        self.add_shot(world, (SALT, made), new);
        let (name, sound) = shot_sound(kind, &mut random);
        let mouth = [0, 1, 2].map(|i| middle[i] + 0.5 * step[i]);
        self.sound_near(world, mouth, name, SoundCategory::Block, sound);
        if kind == Thrown::Rocket {
            let launch = "entity.firework_rocket.launch";
            self.sound_near(world, start, launch, SoundCategory::Ambient, (3.0, 1.0));
        }
        true
>>>>>>> origin/main
    }
}

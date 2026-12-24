//! A throw: the item leaves the hand and an entity leaves the eyes, as vanilla's
//! `Projectile.spawnProjectileFromRotation`.

use orewyn_shared::world::ticks::TickRandom;
use uuid::Uuid;

use super::{Arrow, Flight, Shot, Thrown};
use crate::kernel::combat::{cos, sin};
use crate::kernel::entities::{Entity, SPAWNED};
use crate::kernel::entity_tracking::EntityKind;
use crate::kernel::partition::Position;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::statistics::StatType;
use crate::model::{
    GameMode, Hand, Metadata, MetadataValue, NamedSound, PlayerCommand, SoundCategory, SoundFrom,
};

/// The metadata index of the item that a thrown thing shows.
const ITEM: u8 = 8;
/// The speed of a throw in blocks per tick, and vanilla's scatter at an inaccuracy of 1.
const THROW_SPEED: f64 = 1.5;
pub(super) const SCATTER: f64 = 0.017_227_5;
/// The speed of a thrown potion, and how much higher than the look it goes.
const POTION_SPEED: f64 = 0.5;
const POTION_LIFT: f32 = -20.0;
/// How far below the eyes a throw starts.
const BELOW_EYES: f64 = 0.100_000_001_490_116_12;
pub(super) const RADIANS: f32 = 0.017_453_292;
/// Keeps the random source of throws apart from those of the ticks.
const SALT: u64 = 0x7480;
/// How far a sound of volume 1 or less carries.
const SOUND_RANGE: f64 = 16.0;

/// A number from 0 to 1.
#[expect(clippy::cast_precision_loss, reason = "24 bits fit")]
pub(super) fn unit(random: &mut TickRandom) -> f64 {
    (random.next_u64() >> 40) as f64 / f64::from(1_u32 << 24)
}

/// The way that a player with `yaw` and `pitch` throws at `speed`, scattered as vanilla does.
/// `lift` raises the way alone, as vanilla's potions are thrown upwards.
fn aim(yaw: f32, pitch: f32, lift: f32, speed: f64, random: &mut TickRandom) -> [f64; 3] {
    let up = f64::from((pitch + lift) * RADIANS);
    let (yaw, pitch) = (f64::from(yaw * RADIANS), f64::from(pitch * RADIANS));
    let way = [
        f64::from(-sin(yaw) * cos(pitch)),
        f64::from(-sin(up)),
        f64::from(cos(yaw) * cos(pitch)),
    ];
    let length = way.iter().map(|v| v * v).sum::<f64>().sqrt();
    way.map(|v| (v / length + SCATTER * (unit(random) - unit(random))) * speed)
}

/// What a player is about to send into the air.
pub(super) struct Launch {
    pub kind: Thrown,
    /// `[yaw, pitch]`.
    pub look: [f32; 2],
    /// Degrees to turn the way aside, as for the outer arrows of Multishot.
    pub turn: f32,
    pub speed: f64,
    /// The movement of the player adds to the velocity.
    pub inherits: bool,
    pub metadata: Vec<Metadata>,
    pub arrow: Option<Arrow>,
    /// What a potion does.
    pub potion: Option<Box<super::Potion>>,
    /// Degrees that the way is raised above the look.
    pub lift: f32,
    /// The volume and pitch of the sound, the pitch from the shot's random source.
    pub sound: (f32, fn(&mut TickRandom) -> f32, SoundCategory),
}

impl State {
    /// Throws what the hand holds, if it is a thing to throw, or a bow or a trident to draw back. Returns
    /// whether it was.
    pub(crate) fn throw(
        &mut self,
        player: EntityId,
        hand: Hand,
        hotbar: u8,
        look: [f32; 2],
    ) -> bool {
        let Some(stack) = self.held_in(player, hand, hotbar) else {
            return false;
        };
        if stack.kind.name == "minecraft:crossbow"
            && self.shoot_crossbow(player, hand, hotbar, look)
        {
            return true;
        }
        if matches!(
            &*stack.kind.name,
            "minecraft:bow" | "minecraft:crossbow" | "minecraft:trident"
        ) {
            self.draw(player, hand, hotbar, look);
            return true;
        }
        let Some(kind) = Thrown::of_item(&stack.kind.name) else {
            return false;
        };
        let mode = self.game_mode(player);
        let tick = self.tick;
        let resting = self
            .projectiles
            .ready
            .get(&player)
            .is_some_and(|&t| tick < t);
        if mode == GameMode::Spectator || (kind.cooldown() > 0 && resting) {
            // The client may have taken the item on its own.
            self.show_window(player);
            return true;
        }
        let potion = matches!(kind, Thrown::SplashPotion | Thrown::LingeringPotion)
            .then(|| Box::new(self.potion_of(&stack)));
        let lift = if potion.is_some() { POTION_LIFT } else { 0.0 };
        let speed = if potion.is_some() {
            POTION_SPEED
        } else {
            THROW_SPEED
        };
        let category = if kind == Thrown::SplashPotion {
            SoundCategory::Player
        } else {
            SoundCategory::Neutral
        };
        let mut shown = stack.clone();
        shown.count = 1;
        let launch = Launch {
            kind,
            look,
            turn: 0.0,
            inherits: true,
            speed,
            metadata: vec![(ITEM, MetadataValue::Item(shown))],
            arrow: None,
            potion,
            lift,
            sound: (0.5, throw_pitch, category),
        };
        if self.launch(player, launch).is_none() {
            return true;
        }
        if kind.cooldown() > 0 {
            self.projectiles
                .ready
                .insert(player, tick + kind.cooldown());
        }
        self.count(player, StatType::Used, &stack.kind.name, 1);
        if mode != GameMode::Creative {
            self.inventory(player).use_one_of(hand, hotbar);
            self.show_window(player);
        }
        true
    }

    /// Puts a projectile into the air from a player's eyes, the way the player looks.
    pub(super) fn launch(&mut self, player: EntityId, launch: Launch) -> Option<()> {
        let world = self.members.get(&player)?.clone();
        let at = self.parts.positions.get(&player)?.block();
        let eyes = self.eyes_of(player);
        let start = [at[0], at[1] + eyes - BELOW_EYES, at[2]];
        let entity_kind = EntityKind::by_name(launch.kind.entity())?;
        self.projectiles.made += 1;
        let made = self.projectiles.made;
        let mut random = TickRandom::new(&[self.tick, SALT, made]);
        let [yaw, pitch] = launch.look;
        let aim = aim(yaw, pitch, launch.lift, launch.speed, &mut random);
        let aim = super::enchanted::turned(aim, [yaw, pitch], launch.turn);
        let taken = if launch.inherits {
            self.projectiles.inherited(player, self.tick)
        } else {
            [0.0; 3]
        };
        let velocity = [aim[0] + taken[0], aim[1] + taken[1], aim[2] + taken[2]];

        let hash = crate::model::hash_bytes(world.as_bytes()) ^ SALT;
        let uuid = Uuid::from_u64_pair(hash, made);
        let mut entity = Entity::new(world.clone(), uuid, entity_kind, start);
        entity.velocity = velocity;
        entity.rotation = super::step::facing(velocity);
        entity.metadata = launch.metadata;
        let flight = match launch.kind {
            Thrown::Arrow => Flight::arrow(start, velocity),
            Thrown::Trident => Flight::trident(start, velocity),
            Thrown::SplashPotion | Thrown::LingeringPotion => Flight::potion(start, velocity),
            _ => Flight::thrown(start, velocity),
        };
        entity.shot = Some(Box::new(Shot {
            kind: launch.kind,
            flight,
            owner: Some(player),
            left_owner: false,
            arrow: launch.arrow,
            potion: launch.potion,
        }));
        let id = self.store.spawn();
        self.entities.add(id, entity);
        self.raise_entity(SPAWNED, id);

        let (volume, pitch, category) = launch.sound;
        let sound = (volume, pitch(&mut random));
        self.sound_near(&world, at, launch.kind.throw_sound(), category, sound);
        Some(())
    }
}

/// Vanilla's pitch of a throw.
fn throw_pitch(random: &mut TickRandom) -> f32 {
    0.4 / (narrow(unit(random)) * 0.4 + 0.8)
}

impl State {
    /// How high the eyes of a player are over its feet.
    pub(super) fn eyes_of(&self, player: EntityId) -> f64 {
        let sneaking = self.bodies.get(&player).is_some_and(|b| b.stance.sneaking);
        if sneaking { 1.27 } else { 1.62 }
    }

    /// Plays a vanilla sound to one player, where it stands.
    pub(super) fn sound_to(&mut self, player: EntityId, name: &str) {
        let Some(at) = self.parts.positions.get(&player).map(Position::block) else {
            return;
        };
        let sound = NamedSound {
            name: name.to_owned(),
            category: SoundCategory::Player,
            volume: 1.0,
            pitch: 1.0,
            seed: 0,
        };
        self.send_command(player, PlayerCommand::Sound(SoundFrom::Place(at), sound));
    }

    /// Plays a vanilla sound at `at` to the players of `world` who are near enough.
    pub(crate) fn sound_near(
        &mut self,
        world: &str,
        at: [f64; 3],
        name: &str,
        category: SoundCategory,
        (volume, pitch): (f32, f32),
    ) {
        let range = SOUND_RANGE * f64::from(volume.max(1.0));
        let near = |p: &EntityId| {
            let there = self.members.get(p).is_some_and(|w| w == world);
            let from = self.parts.positions.get(p).map(Position::block);
            there
                && from.is_some_and(|f| {
                    f.iter().zip(at).map(|(a, b)| (a - b).powi(2)).sum::<f64>() < range * range
                })
        };
        let listeners: Vec<EntityId> = self.players.values().copied().filter(near).collect();
        let [x, y, z] = at.map(f64::to_bits);
        let sound = NamedSound {
            name: name.to_owned(),
            category,
            volume,
            pitch,
            seed: crate::model::hash_bytes(&[x, y, z].map(u64::to_le_bytes).concat()).cast_signed(),
        };
        for player in listeners {
            let from = SoundFrom::Place(at);
            self.send_command(player, PlayerCommand::Sound(from, sound.clone()));
        }
    }
}

#[expect(clippy::cast_possible_truncation, reason = "a number from 0 to 1")]
pub(super) fn narrow(v: f64) -> f32 {
    v as f32
}

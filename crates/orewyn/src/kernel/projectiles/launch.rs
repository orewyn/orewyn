//! A throw: the item leaves the hand and an entity leaves the eyes, as vanilla does.

use crate::model::item::ItemStack;
use orewyn_shared::world::ticks::TickRandom;
use orewyn_shared::world::vibrations::Vibration;
use uuid::Uuid;

use super::gateway::Passage;
use super::{Arrow, Shot, Thrown};
use crate::kernel::combat::{cos, sin};
use crate::kernel::entities::{Entity, SPAWNED};
use crate::kernel::entity_acts::Intent;
use crate::kernel::entity_tracking::EntityKind;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::statistics::StatType;
use crate::model::{GameMode, Hand, Metadata, MetadataValue, SoundCategory};

/// The metadata index of the item that a thrown thing shows.
const ITEM: u8 = 8;
/// Vanilla's scatter of a throw at an inaccuracy of 1.
pub(super) const SCATTER: f64 = 0.017_227_5;
/// How far below the eyes a throw starts.
const BELOW_EYES: f64 = 0.100_000_001_490_116_12;
/// How far below the eyes a crossbow shoots a rocket from.
const ROCKET_BELOW_EYES: f64 = 0.150_000_005_960_464_48;
pub(super) const RADIANS: f32 = 0.017_453_292;
/// Keeps the random source of throws apart from those of the ticks.
const SALT: u64 = 0x7480;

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
    /// Its entity type.
    pub entity: &'static str,
    /// `[yaw, pitch]`.
    pub look: [f32; 2],
    /// Degrees to turn the way aside, as for the outer arrows of Multishot.
    pub turn: f32,
    pub speed: f64,
    /// The movement of the player adds to the velocity.
    pub inherits: bool,
    pub metadata: Vec<Metadata>,
    pub arrow: Option<Arrow>,
    pub rocket: Option<super::rocket::Rocket>,
    /// What a potion does.
    pub potion: Option<Box<super::Potion>>,
    /// Degrees that the way is raised above the look.
    pub lift: f32,
    /// The volume and pitch of the sound, the pitch from the shot's random source.
    pub sound: (f32, fn(&mut TickRandom) -> f32, SoundCategory),
}

/// What a thrown thing shows of the stack that it was. A wind charge shows its own look.
fn shown_as(kind: Thrown, stack: &ItemStack) -> Vec<(u8, MetadataValue)> {
    let mut shown = stack.clone();
    shown.count = 1;
    match kind {
        Thrown::WindCharge => Vec::new(),
        _ => vec![(ITEM, MetadataValue::Item(shown))],
    }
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
        if stack.kind.name == super::fishing::ROD {
            self.use_rod(player, hand, hotbar, &stack, look);
            return true;
        }
        if stack.kind.name == super::rocket::ROCKET {
            return self.boost(player, hand, hotbar, &stack);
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
        let (speed, lift) = kind.thrown_at();
        let intent = |held| Intent::Throw { held, look };
        let leaves = (stack.kind.name.as_str(), kind.entity(), speed);
        let Some(speed) = self.ask_shoot(player, (hand, hotbar), leaves, intent) else {
            return true;
        };
        let category = if kind == Thrown::SplashPotion {
            SoundCategory::Player
        } else {
            SoundCategory::Neutral
        };
        let metadata = shown_as(kind, &stack);
        let launch = Launch {
            kind,
            entity: kind.entity(),
            look,
            turn: 0.0,
            inherits: true,
            speed,
            metadata,
            arrow: None,
            rocket: None,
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
    pub(super) fn launch(&mut self, player: EntityId, launch: Launch) -> Option<EntityId> {
        let world = self.members.get(&player)?.clone();
        let at = self.activity.positions.get(&player)?.block();
        let eyes = self.eyes_of(player);
        let below = match launch.kind {
            Thrown::WindCharge => 0.0,
            Thrown::Rocket => ROCKET_BELOW_EYES,
            _ => BELOW_EYES,
        };
        let start = [at[0], at[1] + eyes - below, at[2]];
        let entity_kind = EntityKind::by_name(launch.entity)?;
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
        let id = self.staged.spawn(&mut self.store, &world);
        let uuid = self.free_uuid(Uuid::from_u64_pair(hash, made).into_bytes(), id);
        let mut entity = Entity::new(world.clone(), uuid, entity_kind, start);
        entity.velocity = velocity;
        entity.rotation = super::step::facing(velocity);
        entity.metadata = launch.metadata;
        let flight = launch.kind.flight(start, velocity);
        entity.shot = Some(Box::new(Shot {
            kind: launch.kind,
            flight,
            owner: Some(player),
            thrower: self.uuid_of(player),
            left_owner: false,
            gateway: Passage::default(),
            arrow: launch.arrow,
            rocket: launch.rocket,
            potion: launch.potion,
            wait: super::impact::Wait::default(),
        }));
        self.entities.add(id, entity);
        self.raise_entity(SPAWNED, id);

        let (volume, pitch, category) = launch.sound;
        let sound = (volume, pitch(&mut random));
        self.sound_near(&world, at, launch.kind.throw_sound(), category, sound);
        self.vibrate(&world, Vibration::ProjectileShoot, start, Some(player), &[]);
        Some(id)
    }
}

impl State {
    /// The UUID of a player who is here.
    pub(crate) fn uuid_of(&self, player: EntityId) -> Option<Uuid> {
        let found = self.players.iter().find(|&(_, &p)| p == player);
        found.map(|(&uuid, _)| uuid)
    }
}

/// Vanilla's pitch of a throw.
fn throw_pitch(random: &mut TickRandom) -> f32 {
    0.4 / (narrow(unit(random)) * 0.4 + 0.8)
}

#[expect(clippy::cast_possible_truncation, reason = "a number from 0 to 1")]
pub(super) fn narrow(v: f64) -> f32 {
    v as f32
}

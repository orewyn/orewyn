//! Fishing, as vanilla's `FishingHook` and `FishingRodItem`: a cast rod throws a bobber that
//! floats, a fish bites after a wait, and reeling in brings up loot or pulls what the bobber
//! hangs on.
//!
//! `ponytail:` the world border does not bounce the bobber, and a minecart is not hooked.
//! Upgrade path: both as the other projectiles get them.

mod answers;
mod bait;
mod bite;
mod flight;
mod plugins;
mod reel;
mod targets;
mod water;

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::ticks::TickRandom;
use uuid::Uuid;

use super::launch::{narrow, unit};
use crate::kernel::combat::Enchant;
use crate::kernel::entities::{Entity, SPAWNED};
use crate::kernel::entity_tracking::EntityKind;
use crate::kernel::region::Position;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::ItemStack;
use crate::model::statistics::StatType;
use crate::model::{GameMode, Hand, SoundCategory};

pub(super) const ROD: &str = "minecraft:fishing_rod";
/// Keeps the random source of bobbers apart from those of throws.
const SALT: u64 = 0xF154;
/// How far from its player a bobber may get, squared.
const LINE: f64 = 1024.0;
/// Ticks of waiting that a level of Lure takes off.
const LURE: i32 = 100;

/// What a bobber is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Flying,
    Hooked(EntityId),
    Bobbing,
}

/// The bobber of one player.
#[derive(Debug, Clone)]
pub(super) struct Bobber {
    entity: EntityId,
    owner: Uuid,
    phase: Phase,
    /// Levels of Luck of the Sea.
    luck: i32,
    /// Ticks that Lure takes off the wait.
    lure: i32,
    /// Ticks that it has flown or lain.
    ticks: u32,
    on_ground: bool,
    /// It has been clear of its player, whom it can hook from then on.
    left_owner: bool,
    /// Ticks that it has lain on the ground.
    lying: u32,
    /// Ticks that it has been out of the water while bobbing.
    out_of_water: u32,
    open_water: bool,
    /// Ticks left of a bite.
    nibble: i32,
    /// Ticks until a fish appears.
    until_lured: i32,
    /// Ticks until that fish bites.
    until_hooked: i32,
    /// Degrees from which it comes.
    fish_angle: f32,
    random: TickRandom,
    /// The step that waits for the plugins.
    pending: Option<plugins::Pending>,
    /// What plugins refused that it hooks.
    passed: Vec<EntityId>,
    /// What a plugin's bite brings up.
    baited: Option<crate::model::Baited>,
}

/// A number from `min` to `max`.
fn between(random: &mut TickRandom, min: f32, max: f32) -> f32 {
    min + narrow(unit(random)) * (max - min)
}

impl State {
    /// A use of a fishing rod: reels the bobber in, or casts one.
    pub(super) fn use_rod(
        &mut self,
        player: EntityId,
        hand: Hand,
        hotbar: u8,
        rod: &ItemStack,
        look: [f32; 2],
    ) {
        if self.game_mode(player) == GameMode::Spectator {
            return;
        }
        if self.projectiles.bobbers.contains_key(&player) {
            let Some(decided) = self.ask_reel(player, (hand, hotbar), rod) else {
                return;
            };
            let cost = self.reel_in(player, rod, decided);
            if self.game_mode(player) != GameMode::Creative {
                self.wear_hand(player, hand, hotbar, cost);
            }
            self.show_window(player);
        } else if self.ask_cast(player, (hand, hotbar), look) {
            self.cast(player, rod, look);
        }
    }

    fn cast(&mut self, player: EntityId, rod: &ItemStack, [yaw, pitch]: [f32; 2]) {
        let (Some(world), Some(at), Some(owner)) = (
            self.members.get(&player).cloned(),
            self.activity.positions.get(&player).map(Position::block),
            self.player_uuid(player),
        ) else {
            return;
        };
        let Some(kind) = EntityKind::by_name("fishing_bobber") else {
            return;
        };
        self.projectiles.made += 1;
        let made = self.projectiles.made;
        let mut random = TickRandom::new(&[self.tick, SALT, made]);
        let (position, velocity) =
            flight::thrown_from(at, self.eyes_of(player), [yaw, pitch], &mut random);

        let uuid = Uuid::from_u64_pair(crate::model::hash_bytes(world.as_bytes()) ^ SALT, made);
        let mut entity = Entity::new(world.clone(), uuid, kind, position);
        entity.velocity = velocity;
        entity.rotation = super::step::facing(velocity);
        let id = self.staged.spawn(&mut self.store, &world);
        self.entities.add(id, entity);
        let on = self.enchantments_of(rod);
        let level = |kind| {
            let found = on.iter().find(|e| e.kind == kind);
            found.map_or(0, |e| i32::from(e.level))
        };
        let throw = 0.4 / (between(&mut random, 0.0, 0.4) + 0.8);
        let bobber = Bobber {
            entity: id,
            owner,
            phase: Phase::Flying,
            luck: level(Enchant::LuckOfTheSea),
            lure: level(Enchant::Lure).saturating_mul(LURE),
            ticks: 0,
            on_ground: false,
            left_owner: false,
            lying: 0,
            out_of_water: 0,
            open_water: true,
            nibble: 0,
            until_lured: 0,
            until_hooked: 0,
            fish_angle: 0.0,
            random,
            pending: None,
            passed: Vec::new(),
            baited: None,
        };
        self.show_line(player, Some(&bobber));
        self.projectiles.bobbers.insert(player, bobber);
        self.raise_entity(SPAWNED, id);
        let name = "entity.fishing_bobber.throw";
        self.sound_near(&world, at, name, SoundCategory::Neutral, (0.5, throw));
        self.count(player, StatType::Used, ROD, 1);
    }

    /// The player whose line the entity is the end of.
    pub(crate) fn bobber_owner(&self, entity: EntityId) -> Option<Uuid> {
        let mut bobbers = self.projectiles.bobbers.values();
        bobbers.find(|b| b.entity == entity).map(|b| b.owner)
    }

    pub(crate) fn player_uuid(&self, player: EntityId) -> Option<Uuid> {
        let mut players = self.players.iter();
        players.find(|&(_, &id)| id == player).map(|(&u, _)| u)
    }

    /// Whether the player still holds the line: alive, near, and with a rod in a hand.
    fn holds_line(&mut self, player: EntityId, world: &str, hook: [f64; 3]) -> bool {
        let there = self.members.get(&player).is_some_and(|w| w == world);
        let Some(at) = self.activity.positions.get(&player).map(Position::block) else {
            return false;
        };
        let far: f64 = at.iter().zip(hook).map(|(a, b)| (a - b).powi(2)).sum();
        let watching = self.game_mode(player) == GameMode::Spectator;
        if !there || far > LINE || watching || self.deaths.is_dead(player) {
            return false;
        }
        let inventory = self.inventory(player);
        let main = inventory.held().is_some_and(|s| s.kind.name == ROD);
        let off = inventory.in_hand(Hand::Off, 0);
        main || off.is_some_and(|s| s.kind.name == ROD)
    }

    /// Moves every bobber on by one tick.
    pub(crate) fn tick_fishing(&mut self) {
        let players: Vec<EntityId> = self.projectiles.bobbers.keys().copied().collect();
        for player in players {
            let Some(mut bobber) = self.projectiles.bobbers.remove(&player) else {
                continue;
            };
            let Some(e) = self.entities.all.get(&bobber.entity) else {
                continue;
            };
            let (world, position, simulated) = (e.world().clone(), e.position, self.simulates(e));
            let gone = !self.holds_line(player, &world, position)
                || simulated && !self.step_bobber(player, &world, &mut bobber);
            if gone {
                self.show_line(player, None);
                self.remove_entity(bobber.entity);
                continue;
            }
            self.show_line(player, Some(&bobber));
            self.projectiles.bobbers.insert(player, bobber);
        }
    }
}

/// The block that holds a position.
fn block_of(position: [f64; 3]) -> Pos {
    crate::kernel::drops::block_of(position)
}

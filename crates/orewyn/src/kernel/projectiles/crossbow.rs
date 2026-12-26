//! Loading a crossbow and shooting it, as vanilla's `CrossbowItem`. The arrow stays in the
//! item's `charged_projectiles` component in between.
//!
//! A firework rocket is taken from a hand only, as in vanilla.
//!
//! ponytail: only plain arrows and rockets; and the sounds while the string is drawn are not
//! played.

use std::sync::Arc;

use super::bow::{Draw, FLAGS};
use super::enchanted::turns;
use super::is_arrow;
use super::launch::{Launch, narrow, unit};
use super::rocket::ROCKET;
use super::{Arrow, Enchanted, Thrown};
use crate::kernel::entity_acts::Intent;
use crate::kernel::partition::Position;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::{ItemStack, LoadedProjectile};
use crate::model::statistics::StatType;
use crate::model::{GameMode, Hand, MetadataValue, SoundCategory};

/// The speed of the shot.
const SPEED: f64 = 3.15;
const ARROW: &str = "minecraft:arrow";
const CRITICAL: i8 = 1;
/// The speed of a rocket, and the wear of each one that leaves.
const ROCKET_SPEED: f64 = 1.6;
const ROCKET_WEAR: u32 = 3;

impl State {
    /// Counts the shot, unloads the crossbow and wears it.
    fn spend_crossbow(
        &mut self,
        player: EntityId,
        (hand, hotbar): (Hand, u8),
        held: ItemStack,
        wear: u32,
    ) {
        self.count(player, StatType::Used, "minecraft:crossbow", 1);
        let crossbow = crate::model::DeedItem {
            name: held.kind.name.clone(),
            count: held.count,
        };
        self.deed(player, || crate::model::Deed::ShotCrossbow(crossbow));
        self.inventory(player).set_held(hand, hotbar, Some(held));
        if self.game_mode(player) != GameMode::Creative {
            self.wear_hand(player, hand, hotbar, wear);
        }
    }

    /// Shoots what a crossbow is loaded with. Returns whether it was loaded.
    pub(super) fn shoot_crossbow(
        &mut self,
        player: EntityId,
        hand: Hand,
        hotbar: u8,
        look: [f32; 2],
    ) -> bool {
        let format = self.inventories.data.format.clone();
        let held = self.held_in(player, hand, hotbar);
        let Some((format, mut held)) = format.zip(held) else {
            return false;
        };
        let Some(loaded) = format.loaded(&held.components) else {
            return false;
        };
        let mode = self.game_mode(player);
        let rocket = loaded.name == ROCKET;
        if mode == GameMode::Spectator || (!is_arrow(&loaded.name) && !rocket) {
            return true;
        }
        let arrow = self.inventories.data.table.get(&loaded.name);
        let mut item = arrow.and_then(|kind| ItemStack::new(kind, 1));
        if let Some(item) = &mut item {
            item.components = Arc::clone(&loaded.components);
        }
        let ammo = self.ammo(item.as_ref());
        let (entity, speed) = if rocket {
            (Thrown::Rocket.entity(), ROCKET_SPEED)
        } else {
            (ammo.entity, SPEED)
        };
        let intent = |held| Intent::Throw { held, look };
        let leaves = ("minecraft:crossbow", entity, speed);
        let Some(speed) = self.ask_shoot(player, (hand, hotbar), leaves, intent) else {
            return true;
        };
        let shooting = self.shooting(&held);
        let enchanted = Enchanted::of(&shooting);
        let mut metadata = enchanted.metadata();
        metadata.push((FLAGS, MetadataValue::Byte(CRITICAL)));
        metadata.extend(ammo.metadata());
        let mut shot = 0;
        let loaded_arrows = loaded.extra.saturating_add(1);
        for turn in turns(loaded_arrows, shooting.spread) {
            // Only the arrow in the middle was taken from the inventory.
            let own = turn == 0.0 && !loaded.intangible;
            if rocket {
                let rocket = self.shoot_rocket(player, &loaded, (look, turn), speed);
                shot += u32::from(rocket.is_some());
                continue;
            }
            let launch = Launch {
                kind: Thrown::Arrow,
                entity: ammo.entity,
                look,
                turn,
                inherits: false,
                speed,
                metadata: metadata.clone(),
                rocket: None,
                arrow: Some(Arrow {
                    item: item.clone().filter(|_| own),
                    tipped: ammo.tipped.clone(),
                    critical: true,
                    stuck_for: 0,
                    shakes: 0,
                    spent: false,
                    crossbow: true,
                    enchanted: enchanted.clone(),
                }),
                potion: ammo.potion.clone(),
                lift: 0.0,
                sound: (1.0, |_| 1.0, SoundCategory::Player),
            };
            shot += u32::from(self.launch(player, launch).is_some());
        }
        if shot == 0 {
            return true;
        }
        let wear = if rocket { shot * ROCKET_WEAR } else { shot };
        held.components = format.load(&held.components, None).into();
        self.spend_crossbow(player, (hand, hotbar), held, wear);
        self.show_window(player);
        true
    }

    /// A crossbow that was drawn for long enough takes an arrow.
    pub(super) fn load_crossbow(&mut self, player: EntityId, draw: Draw, ticks: u64) {
        let held = self.held_in(player, draw.hand, draw.hotbar);
        let Some(shooting) = held.map(|h| self.shooting(&h)) else {
            return;
        };
        if ticks < shooting.load_ticks {
            return;
        }
        let Some(format) = self.inventories.data.format.clone() else {
            return;
        };
        let endless = self.game_mode(player) == GameMode::Creative;
        let rocket = self.held_rocket(player, draw.hotbar);
        let slot = self.inventory(player).arrow_slot();
        let arrow = slot.and_then(|at| self.inventory(player).own.get(at).cloned().flatten());
        let taken = match &rocket {
            _ if endless => true,
            Some((hand, _)) => {
                self.inventory(player).use_one_of(*hand, draw.hotbar);
                true
            }
            None => slot.is_some_and(|at| self.inventory(player).take_one(at).is_some()),
        };
        let held = self.held_in(player, draw.hand, draw.hotbar);
        let Some(mut held) = held.filter(|_| taken) else {
            return;
        };
        let stack = rocket.map(|(_, stack)| stack).or(arrow);
        let projectile = LoadedProjectile {
            name: stack.as_ref().map_or(ARROW, |s| &s.kind.name).to_owned(),
            components: stack.map_or_else(Default::default, |s| s.components),
            intangible: endless,
            extra: shooting.projectiles.saturating_sub(1),
        };
        held.components = format.load(&held.components, Some(&projectile)).into();
        self.inventory(player)
            .set_held(draw.hand, draw.hotbar, Some(held));
        self.show_window(player);

        let Some(at) = self.parts.positions.get(&player).map(Position::block) else {
            return;
        };
        let Some(world) = self.members.get(&player).cloned() else {
            return;
        };
        let mut random = orewyn_shared::world::ticks::TickRandom::new(&[self.tick, player.0]);
        let pitch = 1.0 / (narrow(unit(&mut random)) * 0.5 + 1.0) + 0.2;
        let name = "item.crossbow.loading_end";
        self.sound_near(&world, at, name, SoundCategory::Player, (1.0, pitch));
    }

    /// The rocket that a hand holds, the off hand first.
    pub(super) fn held_rocket(
        &mut self,
        player: EntityId,
        hotbar: u8,
    ) -> Option<(Hand, ItemStack)> {
        [Hand::Off, Hand::Main].into_iter().find_map(|hand| {
            let held = self.held_in(player, hand, hotbar)?;
            (held.kind.name == ROCKET).then_some((hand, held))
        })
    }

    fn shoot_rocket(
        &mut self,
        player: EntityId,
        loaded: &LoadedProjectile,
        (look, turn): ([f32; 2], f32),
        speed: f64,
    ) -> Option<EntityId> {
        let kind = self.inventories.data.table.get(ROCKET)?;
        let mut stack = ItemStack::new(kind, 1)?;
        stack.components = Arc::clone(&loaded.components);
        let (rocket, metadata) = self.angled_rocket(&stack);
        let launch = Launch {
            kind: Thrown::Rocket,
            entity: Thrown::Rocket.entity(),
            look,
            turn,
            inherits: false,
            speed,
            metadata,
            arrow: None,
            rocket: Some(rocket),
            potion: None,
            lift: 0.0,
            sound: (1.0, |_| 1.0, SoundCategory::Player),
        };
        self.launch(player, launch)
    }
}

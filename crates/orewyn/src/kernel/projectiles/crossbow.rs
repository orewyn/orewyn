//! Loading a crossbow and shooting it, as vanilla's `CrossbowItem`. The arrow stays in the
//! item's `charged_projectiles` component in between.
//!
//! ponytail: only plain arrows, not fireworks; and the sounds while the string is drawn
//! are not played.

use super::bow::{Draw, FLAGS};
use super::enchanted::turns;
use super::launch::{Launch, narrow, unit};
use super::{Arrow, Enchanted, Thrown};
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

impl State {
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
        if mode == GameMode::Spectator || loaded.name != ARROW {
            return true;
        }
        let arrow = self.inventories.data.table.get(ARROW);
        let item = arrow.and_then(|kind| ItemStack::new(kind, 1));
        let shooting = self.shooting(&held);
        let enchanted = Enchanted::of(&shooting);
        let mut metadata = enchanted.metadata();
        metadata.push((FLAGS, MetadataValue::Byte(CRITICAL)));
        let mut shot = 0;
        let loaded_arrows = loaded.extra.saturating_add(1);
        for turn in turns(loaded_arrows, shooting.spread) {
            // Only the arrow in the middle was taken from the inventory.
            let own = turn == 0.0 && !loaded.intangible;
            let launch = Launch {
                kind: Thrown::Arrow,
                look,
                turn,
                inherits: false,
                speed: SPEED,
                metadata: metadata.clone(),
                arrow: Some(Arrow {
                    item: item.clone().filter(|_| own),
                    critical: true,
                    stuck_for: 0,
                    shakes: 0,
                    spent: false,
                    crossbow: true,
                    enchanted: enchanted.clone(),
                }),
                potion: None,
                lift: 0.0,
                sound: (1.0, |_| 1.0, SoundCategory::Player),
            };
            shot += u32::from(self.launch(player, launch).is_some());
        }
        if shot == 0 {
            return true;
        }
        self.count(player, StatType::Used, "minecraft:crossbow", 1);
        held.components = format.load(&held.components, None).into();
        if mode != GameMode::Creative && held.kind.max_damage > 0 {
            held.damage += self.unspared(player, &held, shot);
        }
        let broken = held.kind.max_damage > 0 && held.damage >= held.kind.max_damage;
        if broken {
            self.count_broken(player, Some(held.kind.name.clone()));
        }
        self.inventory(player)
            .set_held(hand, hotbar, (!broken).then_some(held));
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
        let slot = self.inventory(player).arrow_slot();
        let taken = match slot {
            _ if endless => true,
            Some(at) => self.inventory(player).take_one(at).is_some(),
            None => false,
        };
        let held = self.held_in(player, draw.hand, draw.hotbar);
        let Some(mut held) = held.filter(|_| taken) else {
            return;
        };
        let projectile = LoadedProjectile {
            name: ARROW.to_owned(),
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
}

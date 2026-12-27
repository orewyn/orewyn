//! Drawing back and letting go: what a use of a bow or a trident does, and the bow's shot, as
//! vanilla does.

use orewyn_shared::world::ticks::TickRandom;

use super::enchanted::turns;
use super::launch::{Launch, narrow, unit};
use super::{Arrow, Enchanted, Thrown};
use crate::kernel::entity_acts::Intent;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::statistics::StatType;
use crate::model::{EquipmentSlot, GameMode, Hand, MetadataValue, SoundCategory};

/// The metadata index and the bit of the flag of an arrow that does more damage.
pub(super) const FLAGS: u8 = 8;
pub(super) const CRITICAL: i8 = 1;
/// Ticks of a full draw, and the speed of an arrow of one.
const FULL_DRAW: f32 = 20.0;
const FULL_SPEED: f64 = 3.0;
/// The least draw that shoots.
const LEAST: f32 = 0.1;

/// A bow or a trident that a player draws back.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Draw {
    since: u64,
    pub(super) hand: Hand,
    pub(super) hotbar: u8,
}

/// Vanilla's power of a draw of `ticks`.
fn power(ticks: u64) -> f32 {
    let part = f32::from(u8::try_from(ticks.min(100)).unwrap_or(100)) / FULL_DRAW;
    (part.mul_add(part, part * 2.0) / 3.0).min(1.0)
}

impl State {
    /// The player uses a bow or a trident: the draw starts, if there is something to send.
    pub(super) fn draw(&mut self, player: EntityId, hand: Hand, hotbar: u8, look: [f32; 2]) {
        // Vanilla takes the look of the use as the look of the player.
        if let Some(at) = self.activity.positions.get_mut(&player) {
            [at.yaw, at.pitch] = look;
        }
        let mode = self.game_mode(player);
        let Some(held) = self.held_in(player, hand, hotbar) else {
            return;
        };
        let armed = if matches!(&*held.kind.name, "minecraft:bow" | "minecraft:crossbow") {
            mode == GameMode::Creative
                || self.inventory(player).arrow_slot().is_some()
                || (held.kind.name == "minecraft:crossbow"
                    && self.held_rocket(player, hotbar).is_some())
        } else {
            // A trident that its throw would break stays in the hand.
            held.damage + 1 < held.kind.max_damage
        };
        // A Riptide trident is only drawn where it can carry its thrower.
        let dry = held.kind.name == "minecraft:trident"
            && self.shooting(&held).riptide > 0
            && !self.in_water_or_rain(player);
        if armed && !dry && mode != GameMode::Spectator {
            let draw = Draw {
                since: self.tick,
                hand,
                hotbar,
            };
            self.projectiles.draws.insert(player, draw);
        }
    }

    /// Whether the player draws what it still holds.
    pub(crate) fn draws(&self, player: EntityId) -> bool {
        let Some(draw) = self.projectiles.draws.get(&player) else {
            return false;
        };
        let held = match draw.hand {
            Hand::Off => self.item_in(player, EquipmentSlot::OffHand),
            Hand::Main => self
                .inventories
                .players
                .get(&player)
                .filter(|inventory| inventory.selected == draw.hotbar)
                .and_then(|_| self.item_in(player, EquipmentSlot::MainHand)),
        };
        let held = held
            .as_deref()
            .map(|item| item.trim_start_matches("minecraft:"));
        matches!(held, Some("bow" | "crossbow" | "trident"))
    }

    /// The player lets go of what it uses: a shield goes down, what is drawn back goes.
    pub(crate) fn release_item(&mut self, player: EntityId) {
        self.lower_shield(player);
        self.release_food(player);
        self.inventory(player).emptying = None;
        let Some(draw) = self.projectiles.draws.remove(&player) else {
            return;
        };
        let Some(look) = self
            .activity
            .positions
            .get(&player)
            .map(|p| [p.yaw, p.pitch])
        else {
            return;
        };
        if self.deaths.is_dead(player) {
            return;
        }
        let ticks = self.tick.saturating_sub(draw.since);
        self.release_draw(player, draw, ticks, look);
    }

    /// Lets go of a draw of `ticks`.
    pub(crate) fn release_draw(
        &mut self,
        player: EntityId,
        draw: Draw,
        ticks: u64,
        look: [f32; 2],
    ) {
        let same_slot = draw.hand == Hand::Off || self.inventory(player).selected == draw.hotbar;
        let held = self.held_in(player, draw.hand, draw.hotbar);
        let Some(held) = held.filter(|_| same_slot) else {
            return;
        };
        match &*held.kind.name {
            "minecraft:bow" => self.release_bow(player, draw, ticks, look),
            "minecraft:crossbow" => self.load_crossbow(player, draw, ticks),
            "minecraft:trident" => self.release_trident(player, draw, ticks, look),
            _ => {}
        }
    }

    fn release_bow(&mut self, player: EntityId, draw: Draw, ticks: u64, look: [f32; 2]) {
        let power = power(ticks);
        if power < LEAST {
            return;
        }
        let Some(bow) = self.held_in(player, draw.hand, draw.hotbar) else {
            return;
        };
        let shooting = self.shooting(&bow);
        let endless = self.game_mode(player) == GameMode::Creative;
        let slot = self.inventory(player).arrow_slot();
        let stack = slot.and_then(|at| self.inventory(player).own.get(at).cloned().flatten());
        // A creative player and Infinity, which keeps only plain arrows, keep the arrow,
        // and the shot one gives nobody an arrow.
        let plain = stack
            .as_ref()
            .is_some_and(|s| s.kind.name == "minecraft:arrow");
        let kept = endless || (shooting.infinite && plain);
        if slot.is_none() && !kept {
            return;
        }
        let ammo = self.ammo(stack.as_ref());
        let intent = |_| Intent::Release { draw, ticks, look };
        let leaves = ("minecraft:bow", ammo.entity, f64::from(power) * FULL_SPEED);
        let at = (draw.hand, draw.hotbar);
        let Some(speed) = self.ask_shoot(player, at, leaves, intent) else {
            return;
        };
        let item = match slot {
            Some(at) if !kept => self.inventory(player).take_one(at),
            _ if kept => None,
            _ => return,
        };
        let critical = power >= 1.0;
        let flags = if critical { CRITICAL } else { 0 };
        let enchanted = Enchanted::of(&shooting);
        let mut metadata = enchanted.metadata();
        metadata.push((FLAGS, MetadataValue::Byte(flags)));
        metadata.extend(ammo.metadata());
        let mut launched = 0;
        for turn in turns(shooting.projectiles, shooting.spread) {
            let launch = Launch {
                kind: Thrown::Arrow,
                entity: ammo.entity,
                look,
                turn,
                inherits: true,
                speed,
                metadata: metadata.clone(),
                rocket: None,
                arrow: Some(Arrow {
                    item: item.clone().filter(|_| turn == 0.0),
                    tipped: ammo.tipped.clone(),
                    critical,
                    stuck_for: 0,
                    shakes: 0,
                    spent: false,
                    crossbow: false,
                    enchanted: enchanted.clone(),
                }),
                potion: ammo.potion.clone(),
                lift: 0.0,
                sound: (1.0, shot_pitch, SoundCategory::Player),
            };
            launched += u32::from(self.launch(player, launch).is_some());
        }
        if launched == 0 {
            return;
        }
        self.count(player, StatType::Used, "minecraft:bow", 1);
        if !endless {
            if draw.hand == Hand::Main {
                self.wear_held(player, draw.hotbar, launched);
            }
            self.show_window(player);
        }
    }
}

/// Vanilla's pitch of a shot, without the part that grows with the draw.
fn shot_pitch(random: &mut TickRandom) -> f32 {
    1.0 / (narrow(unit(random)) * 0.4 + 1.2) + 0.5
}

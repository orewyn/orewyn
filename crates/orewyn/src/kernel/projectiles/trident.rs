//! Throwing a trident and what it does to what it meets, as in vanilla.

use super::bow::Draw;
use super::launch::Launch;
use super::{Arrow, Enchanted, Shot, Thrown};
use crate::kernel::entity_acts::Intent;
use crate::kernel::item_events::DAMAGE as DAMAGE_ITEM;
use crate::kernel::melee::{OnHit, Projectile};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::vehicle::Harm;
use crate::model::statistics::StatType;
use crate::model::{GameMode, Hand, MetadataValue, SoundCategory};

/// The least ticks of a draw that throws, and the speed of the throw.
const LEAST_TICKS: u64 = 10;
const SPEED: f64 = 2.5;
const DAMAGE: f32 = 8.0;
/// The metadata index of the loyalty of a thrown trident.
const LOYALTY: u8 = 11;

impl State {
    pub(super) fn release_trident(
        &mut self,
        player: EntityId,
        draw: Draw,
        ticks: u64,
        look: [f32; 2],
    ) {
        if ticks < LEAST_TICKS {
            return;
        }
        let endless = self.game_mode(player) == GameMode::Creative;
        let Some(held) = self.held_in(player, draw.hand, draw.hotbar) else {
            return;
        };
        let shooting = self.shooting(&held);
        if shooting.riptide > 0 {
            if self.in_water_or_rain(player) {
                self.count(player, StatType::Used, "minecraft:trident", 1);
                // ponytail: a trident in the off hand does not wear, as with bows.
                if !endless && draw.hand == Hand::Main {
                    self.wear_held(player, draw.hotbar, 1);
                    self.show_window(player);
                }
                self.start_spin(player, shooting.riptide);
            }
            return;
        }
        let intent = |_| Intent::Release { draw, ticks, look };
        let leaves = ("minecraft:trident", "trident", SPEED);
        let at = (draw.hand, draw.hotbar);
        let Some(speed) = self.ask_shoot(player, at, leaves, intent) else {
            return;
        };
        let enchanted = Enchanted::of(&shooting);
        let loyalty = i8::try_from(shooting.loyalty).unwrap_or(i8::MAX);
        let metadata = vec![(LOYALTY, MetadataValue::Byte(loyalty))];
        let Some(mut item) = self.held_in(player, draw.hand, draw.hotbar) else {
            return;
        };
        // Unbreaking may spare the throw, which then raises nothing.
        let cost = self.unspared(player, &item, 1);
        // A creative player keeps its trident, and the thrown one gives nobody a trident.
        let watched = self.watched(DAMAGE_ITEM);
        let thrown = (!endless).then(|| {
            item.count = 1;
            // A plugin that watches `damage-item` decides first.
            item.damage += if watched { 0 } else { cost };
            item.clone()
        });
        let launch = Launch {
            kind: Thrown::Trident,
            entity: Thrown::Trident.entity(),
            look,
            turn: 0.0,
            inherits: true,
            speed,
            metadata,
            rocket: None,
            arrow: Some(Arrow {
                item: thrown,
                tipped: None,
                critical: false,
                stuck_for: 0,
                shakes: 0,
                spent: false,
                crossbow: false,
                enchanted,
            }),
            potion: None,
            lift: 0.0,
            sound: (1.0, |_| 1.0, SoundCategory::Player),
        };
        let Some(flying) = self.launch(player, launch) else {
            return;
        };
        if watched && !endless && cost > 0 {
            self.hold_thrown_damage(player, flying, &item, cost);
        }
        self.count(player, StatType::Used, "minecraft:trident", 1);
        if !endless {
            let _ = self.inventory(player).use_one_of(draw.hand, draw.hotbar);
            self.show_window(player);
        }
    }

    /// Wears a trident in the air, whose throw the plugins allowed to cost durability.
    pub(crate) fn apply_thrown_wear(
        &mut self,
        id: EntityId,
        cost: u32,
    ) -> Result<(), &'static str> {
        let shot = self.entities.all.get_mut(&id).and_then(|e| e.shot.as_mut());
        let item = shot.and_then(|s| s.arrow.as_mut()?.item.as_mut());
        let item = item.ok_or("the trident is gone")?;
        item.damage = item.damage.saturating_add(cost);
        Ok(())
    }

    /// The trident met a player or a mob: it hurts and drops off.
    pub(super) fn trident_hit(
        &mut self,
        id: EntityId,
        world: &str,
        mut shot: Box<Shot>,
        target: EntityId,
    ) {
        let at = shot.flight.position;
        self.sound_near(
            world,
            at,
            "item.trident.hit",
            SoundCategory::Neutral,
            (1.0, 1.0),
        );
        self.harm_vehicle(world, target, Harm::hit(DAMAGE, shot.owner));
        self.hit_crystal(world, target, shot.owner);
        // A vehicle, and a mob that has no health, count as hurt.
        let player = self.members.contains_key(&target);
        let channels = shot.arrow.as_ref().is_some_and(|a| a.enchanted.channeling);
        if player || self.mob_at(target).is_some() {
            let hit = Projectile {
                attacker: shot.owner,
                direct: Some(shot.kind.entity()),
                // The flight has turned back already.
                velocity: shot.flight.velocity.map(|v| -v),
                kind: "trident",
                amount: DAMAGE,
                knocks_back: false,
                shove: None,
            };
            let on_hit = OnHit {
                channels,
                ..OnHit::default()
            };
            self.projectile_hit_then(target, &hit, on_hit);
        } else if channels {
            self.channel_entity(world, target, shot.owner);
        }
        if let Some(arrow) = &mut shot.arrow {
            arrow.spent = true;
        }
        self.keep_shot(id, shot);
    }
}

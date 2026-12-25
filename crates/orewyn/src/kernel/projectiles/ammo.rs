//! The kinds of arrow, as vanilla's `#minecraft:arrows`: what a shot of each is, and what a
//! tipped or a spectral one does to who it hits.

use super::{Shot, Thrown};
use crate::kernel::combat::Potion;
use crate::kernel::entity_tracking::EntityKind;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::ItemStack;
use crate::model::{Effect, EffectInstance, INFINITE, MetadataValue};

const TIPPED: &str = "minecraft:tipped_arrow";
const SPECTRAL: &str = "minecraft:spectral_arrow";
/// The metadata index of the colour of an arrow's effects.
const COLOR: u8 = 11;
/// What vanilla's tipped arrow multiplies the durations of its potion by.
const TIPPED_SCALE: f32 = 0.125;
/// The ticks that a spectral arrow makes its victim glow.
const GLOW: i32 = 200;
/// The ticks in a block after which a tipped arrow is a plain one.
const WEARS_OFF: u32 = 600;

fn tipped(stack: &ItemStack) -> bool {
    stack.kind.name == TIPPED
}

/// Whether a bow or a crossbow shoots `item`.
pub(crate) fn is_arrow(item: &str) -> bool {
    matches!(item, "minecraft:arrow" | TIPPED | SPECTRAL)
}

/// What an item is once shot.
pub(super) struct Ammo {
    /// Its entity type.
    pub entity: &'static str,
    /// The effects that it gives, of a tipped one.
    pub potion: Option<Box<Potion>>,
    /// One of the tipped arrow, which its potion is read off again.
    pub tipped: Option<ItemStack>,
}

impl Ammo {
    /// What clients are told beside the flags: the colour of the effects.
    pub(super) fn metadata(&self) -> Option<(u8, MetadataValue)> {
        let color = self.potion.as_ref()?.color.cast_signed();
        Some((COLOR, MetadataValue::Int(color)))
    }
}

impl State {
    /// What a shot of the arrow `stack` is; a plain one without an item.
    pub(super) fn ammo(&self, stack: Option<&ItemStack>) -> Ammo {
        if stack.is_some_and(|s| s.kind.name == SPECTRAL) {
            return Ammo {
                entity: "spectral_arrow",
                potion: None,
                tipped: None,
            };
        }
        let potion = stack.map(|s| {
            let mut potion = self.potion_of(s);
            // The item's own component, which its changes do not repeat.
            if s.kind.name == TIPPED && potion.duration_scale.to_bits() == 1.0_f32.to_bits() {
                potion.duration_scale = TIPPED_SCALE;
            }
            Box::new(potion)
        });
        // A tipped arrow without effects, as of water, still has its colour.
        let mut one = stack.filter(|s| tipped(s)).cloned();
        if let Some(one) = &mut one {
            one.count = 1;
        }
        Ammo {
            entity: "arrow",
            potion: potion.filter(|p| !p.effects.is_empty() || stack.is_some_and(tipped)),
            tipped: one,
        }
    }

    /// Gives `target`, which the arrow `id` hurt, the effects of the arrow.
    pub(super) fn arrow_effects(&mut self, id: EntityId, shot: &Shot, target: EntityId) {
        let entity = self.entities.all.get(&id);
        let spectral =
            entity.is_some_and(|e| Some(e.kind) == EntityKind::by_name("spectral_arrow"));
        let glow = spectral.then(|| EffectInstance::new(Effect::Glowing, 0, GLOW));
        let potion = shot.potion.as_deref();
        let scale = potion.map_or(1.0, |p| p.duration_scale);
        let tipped = potion.into_iter().flat_map(|p| &p.effects);
        let given: Vec<EffectInstance> = tipped.map(|e| scaled(e, scale)).chain(glow).collect();
        for effect in given {
            if self.deaths.is_dead(target) {
                return;
            }
            if effect.effect.is_instant() {
                self.instant(target, shot.owner, shot.flight.position, &effect, 1.0);
            } else {
                self.give_effect_to(target, effect);
            }
        }
    }

    /// A tipped arrow that has stuck for long loses its effects.
    pub(super) fn wear_off(&mut self, id: EntityId, shot: &mut Shot) {
        let worn = shot
            .arrow
            .as_ref()
            .is_some_and(|a| a.stuck_for >= WEARS_OFF);
        if shot.kind != Thrown::Arrow || !worn || shot.potion.take().is_none() {
            return;
        }
        if let Some(arrow) = &mut shot.arrow {
            arrow.tipped = None;
        }
        let plain = self.inventories.data.table.get("minecraft:arrow");
        let plain = plain.and_then(|kind| ItemStack::new(kind, 1));
        if let Some(item) = shot.arrow.as_mut().and_then(|a| a.item.as_mut())
            && let Some(plain) = plain
        {
            self.made_flow(&plain, crate::kernel::item_flow::Cause::Crafted);
            *item = plain;
        }
        if let Some(e) = self.entities.all.get_mut(&id) {
            e.describe(vec![(COLOR, MetadataValue::Int(-1))]);
        }
    }
}

/// The effect for `scale` of its time, at least a tick, as vanilla's `withScaledDuration`.
fn scaled(effect: &EffectInstance, scale: f32) -> EffectInstance {
    let mut given = effect.clone();
    if given.duration != INFINITE {
        #[expect(clippy::cast_possible_truncation, reason = "vanilla floors the ticks")]
        let ticks = (f64::from(given.duration) * f64::from(scale)).floor() as i32;
        given.duration = ticks.max(1);
    }
    given
}

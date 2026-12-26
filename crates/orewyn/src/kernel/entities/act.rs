//! What `host:entities/any` does to a player or an entity, whoever spawned it
//! ([ADR-0639](../../../../../docs/adr/ADR-0639-plugins-act-on-any-entity.md)).

use uuid::Uuid;

use crate::kernel::entities::Entity;
use crate::kernel::events::wire::{Teleport, TeleportCause};
use crate::kernel::item_flow::Cause;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::ItemStack;
use crate::model::{BodyChange, EquipmentSlot};

/// The damage of a kill, more than any health.
const KILL: f32 = 1.0e9;

/// One act on a player or an entity that is there when the tick ends.
#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    /// Put it somewhere.
    Place {
        /// The world ID; `None` keeps its own.
        world: Option<String>,
        /// Where; `None` keeps its own place.
        position: Option<[f64; 3]>,
        /// `[yaw, pitch]`.
        rotation: [f32; 2],
    },
    /// Take it away, unless it is a player.
    Remove,
    /// Kill a player or a mob; take anything else away.
    Kill,
    /// Damage, velocity, effects or an attribute.
    Body(BodyChange),
    /// What it holds and wears, by slot; `None` empties one.
    Equip(Vec<(EquipmentSlot, Option<ItemStack>)>),
}

impl State {
    /// Does nothing when no player or entity has the UUID.
    pub(crate) fn apply_any_act(&mut self, uuid: Uuid, act: Act) {
        let player = self.players.get(&uuid).copied();
        let Some(id) = player.or_else(|| self.entities.by_uuid.get(&uuid).copied()) else {
            return;
        };
        match act {
            Act::Place {
                world,
                position,
                rotation,
            } => self.put_at(id, world, position, rotation),
            Act::Remove if player.is_none() => self.remove_entity(id),
            Act::Remove => {}
            Act::Kill if player.is_some() => self.change_body(id, killed()),
            Act::Kill => self.kill_entity(id),
            Act::Body(change) if player.is_some() => self.change_body(id, change),
            Act::Body(change) => self.change_mob(id, change),
            Act::Equip(slots) if player.is_some() => self.equip_player(id, slots),
            Act::Equip(slots) => self.equip_mob(id, slots),
        }
    }

    fn put_at(
        &mut self,
        id: EntityId,
        world: Option<String>,
        position: Option<[f64; 3]>,
        rotation: [f32; 2],
    ) {
        let Some((own, at, _)) = self.place_of(id) else {
            return;
        };
        let world = world.unwrap_or(own);
        let position = position.unwrap_or(at);
        if self.entities.all.contains_key(&id) {
            self.entities.move_to(id, &world);
        }
        if let Some(e) = self.entities.all.get_mut(&id) {
            (e.position, e.rotation) = (position, rotation);
            e.velocity = [0.0; 3];
        } else {
            let to = Teleport {
                world,
                position,
                rotation,
                cause: TeleportCause::Plugin,
                moves: true,
            };
            self.ask_teleport(id, to);
        }
    }

    /// Whether it is a mob with a body, which takes damage and wears gear.
    fn can_be_hurt(&self, id: EntityId) -> bool {
        self.entities.all.get(&id).is_some_and(Entity::has_body)
    }

    fn kill_entity(&mut self, id: EntityId) {
        if self.can_be_hurt(id) {
            // One that is dying already has no `mob_at`, and keeps its death.
            self.harm_mob(id, "generic_kill", KILL);
        } else {
            self.remove_entity(id);
        }
    }

    fn harm_mob(&mut self, id: EntityId, kind: &str, amount: f32) {
        if let Some(data) = self.player_settings.combat.clone() {
            self.hurt_mob(&data, id, kind, amount);
        }
    }

    fn change_mob(&mut self, id: EntityId, change: BodyChange) {
        match change {
            BodyChange::Damage(kind, amount) => self.harm_mob(id, &kind, amount),
            BodyChange::Velocity(velocity) => {
                if let Some(e) = self.entities.all.get_mut(&id) {
                    (e.velocity, e.pushed) = (velocity, true);
                }
            }
            BodyChange::AddEffect(effect) => self.give_mob_effect(id, effect),
            BodyChange::RemoveEffect(effect) => self.take_mob_effects(id, Some(effect)),
            BodyChange::ClearEffects => self.take_mob_effects(id, None),
            BodyChange::Attribute(name, value) => self.set_mob_attribute(id, name, value),
            // What only a player has.
            BodyChange::Vitals { .. } | BodyChange::Experience(_) => {}
        }
    }

    fn equip_player(&mut self, id: EntityId, slots: Vec<(EquipmentSlot, Option<ItemStack>)>) {
        if self.deaths.is_dead(id) {
            return;
        }
        self.player_flow(id, None, Cause::Plugin);
        let inventory = self.inventory(id);
        for (slot, stack) in slots {
            let at = inventory.index_of(slot);
            if let Some(held) = inventory.own.get_mut(at) {
                *held = stack;
            }
        }
        self.show_window(id);
    }

    fn equip_mob(&mut self, id: EntityId, slots: Vec<(EquipmentSlot, Option<ItemStack>)>) {
        if !self.can_be_hurt(id) {
            return;
        }
        for (slot, stack) in slots {
            self.set_gear(id, slot, stack);
        }
    }
}

/// The change that kills a player, through the same path as `set-health` 0.
fn killed() -> BodyChange {
    BodyChange::Vitals {
        health: Some(0.0),
        food: None,
        saturation: None,
        level: None,
        progress: None,
    }
}

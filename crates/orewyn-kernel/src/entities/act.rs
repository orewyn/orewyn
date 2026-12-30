//! What `host:entities/any` does to a player or an entity, whoever spawned it
//! ([ADR-0642](../../../../docs/adr/ADR-0642-plugins-act-on-any-entity.md)).

mod equip;

use uuid::Uuid;

use crate::kernel::entities::Entity;
use crate::kernel::entities::sizes::living_size;
use crate::kernel::events::wire::{Teleport, TeleportCause};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::ItemStack;
use crate::model::{BodyChange, EquipmentSlot, Hand, PlayerCommand, SwingAnimation};

/// The damage of a kill, more than any health.
const KILL: f32 = 1.0e9;

/// One act on a player or an entity that is there when the tick ends.
#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    /// Put it somewhere.
    Place {
        /// The world ID; `None` keeps its own.
        world: Option<String>,
        /// Where.
        position: [f64; 3],
        /// `[yaw, pitch]`.
        rotation: [f32; 2],
    },
    /// Turn it where it is, to `[yaw, pitch]`; it stays on what it rides.
    Turn([f32; 2]),
    /// Take it away, unless it is a player.
    Remove,
    /// Kill a player or a mob; take anything else away.
    Kill,
    /// Damage, velocity, effects or an attribute.
    Body(BodyChange),
    /// Damage that comes from somewhere.
    Strike {
        /// The damage type, without `minecraft:`.
        kind: String,
        /// How much.
        amount: f32,
        /// Where from.
        origin: Origin,
    },
    /// What it holds and wears, by slot; `None` empties one.
    Equip(Vec<(EquipmentSlot, Option<ItemStack>)>),
    /// Tie it to the player, mob or boat `holder`, or take its leash off.
    Leash {
        /// Who holds it then.
        holder: Option<Uuid>,
        /// The player in whose name, whom the plugins are asked about.
        by: Option<Uuid>,
    },
    /// Put it on the player or entity with this UUID.
    Mount(Uuid),
    /// Take it off what it rides.
    Dismount,
    /// Swing an arm of a player or a living entity.
    Swing {
        /// Which arm.
        hand: Hand,
        /// How it moves.
        animation: SwingAnimation,
    },
    /// Give it a tag, or take one away.
    Tag {
        /// The tag, one word.
        tag: String,
        /// Whether it gets it.
        add: bool,
    },
}

/// Where a hit comes from, as vanilla's `damage` says it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Origin {
    /// A point.
    At([f64; 3]),
    /// The entity `by` that touches the victim, and the one that caused it.
    By {
        /// What the knockback pushes away from.
        by: Uuid,
        /// Who the death message names.
        cause: Uuid,
    },
}

impl State {
    /// The player or entity with `uuid`.
    pub(crate) fn any_by_uuid(&self, uuid: Uuid) -> Option<EntityId> {
        let player = self.players.get(&uuid).copied();
        player.or_else(|| self.entities.by_uuid.get(&uuid).copied())
    }

    /// Whether it is a living entity that is no player, as vanilla counts them.
    pub(crate) fn is_living(&self, id: EntityId) -> bool {
        let kind = self.entities.all.get(&id).and_then(|e| e.kind.info());
        kind.is_some_and(|k| living_size(k.name).is_some())
    }

    /// Does nothing when no player or entity has the UUID.
    pub(crate) fn apply_any_act(&mut self, uuid: Uuid, act: Act) {
        if let Act::Leash { holder, by } = act {
            return self.plugin_leash(uuid, holder, by);
        }
        let Some(id) = self.any_by_uuid(uuid) else {
            if let Some(id) = self.chunked_id(uuid) {
                self.apply_chunked_act(id, act);
            }
            return;
        };
        let player = self.players.get(&uuid);
        match act {
            Act::Place {
                world,
                position,
                rotation,
            } => self.put_at(id, world, position, rotation),
            Act::Turn(rotation) => self.turn(id, rotation),
            Act::Remove if player.is_none() => self.remove_entity(id),
            Act::Kill if player.is_some() => self.change_body(id, killed()),
            Act::Kill => self.kill_entity(id),
            Act::Body(change) if player.is_some() => self.change_body(id, change),
            Act::Body(change) => self.change_mob(id, change),
            Act::Strike {
                kind,
                amount,
                origin,
            } => self.strike_from(id, &kind, amount, origin),
            Act::Equip(slots) if player.is_some() => self.equip_player(id, slots),
            Act::Equip(slots) => self.equip_mob(id, slots),
            Act::Mount(vehicle) => self.mount_any(id, vehicle),
            Act::Dismount => self.unmount(id),
            Act::Swing { hand, animation } if player.is_some() || self.is_living(id) => {
                self.show_swing(id, hand, animation);
            }
            // A player stays, and only what lives has an arm.
            Act::Remove | Act::Swing { .. } | Act::Leash { .. } => {}
            Act::Tag { tag, add: true } => {
                self.entities.tags.add(id, &tag);
            }
            Act::Tag { tag, add: false } => {
                self.entities.tags.remove(id, &tag);
            }
        }
    }

    pub(crate) fn put_at(
        &mut self,
        id: EntityId,
        world: Option<String>,
        position: [f64; 3],
        rotation: [f32; 2],
    ) {
        let Some((own, ..)) = self.place_of(id) else {
            return;
        };
        let world = world.unwrap_or_else(|| own.clone());
        // It may have unloaded since the call; a dead player would come back to life.
        if self.worlds.row(&world).is_none() || self.deaths.is_dead(id) {
            return;
        }
        if self.entities.all.contains_key(&id) {
            self.entities.move_to(id, &world);
        }
        if let Some(e) = self.entities.all.get_mut(&id) {
            (e.position, e.rotation) = (position, rotation);
            e.velocity = [0.0; 3];
        } else {
            let to = Teleport {
                moves: world != own,
                world,
                position,
                rotation,
                cause: TeleportCause::Plugin,
            };
            self.ask_teleport(id, to);
        }
    }

    fn turn(&mut self, id: EntityId, rotation: [f32; 2]) {
        if let Some(e) = self.entities.all.get_mut(&id) {
            e.rotation = rotation;
        } else if let Some(old) = self.activity.positions.get(&id).copied()
            && !self.deaths.is_dead(id)
        {
            self.set_position(id, old.moved(None, Some(rotation)));
            self.send_command(id, PlayerCommand::Turn(rotation));
        }
    }

    /// Whether it is a mob with a body, which takes damage and wears gear.
    fn can_be_hurt(&self, id: EntityId) -> bool {
        self.entities.all.get(&id).is_some_and(Entity::has_body)
    }

    /// Whether a mob has no health left: its death plays, or waits for the plugins.
    pub(crate) fn fallen(&self, id: EntityId) -> bool {
        self.entities
            .all
            .get(&id)
            .is_some_and(|e| e.wounds.is_dying() || e.wounds.health.is_some_and(|h| h <= 0.0))
    }

    pub(crate) fn kill_entity(&mut self, id: EntityId) {
        if self.mob_at(id).is_some() {
            self.harm_mob(id, "generic_kill", KILL);
        } else if !self.fallen(id) {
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
            BodyChange::AddEffect(effect) => {
                self.give_mob_effect(id, effect);
            }
            BodyChange::RemoveEffect(effect) => {
                self.take_mob_effects(id, Some(effect));
            }
            BodyChange::ClearEffects => {
                self.take_mob_effects(id, None);
            }
            BodyChange::Attribute(name, value) => self.set_mob_base(id, name, value),
            BodyChange::AddModifier(name, modifier) => self.add_mob_modifier(id, name, modifier),
            BodyChange::RemoveModifier(name, modifier) => {
                self.remove_mob_modifier(id, name, &modifier);
            }
            // What only a player has.
            BodyChange::Vitals { .. } | BodyChange::Experience { .. } => {}
        }
    }
}

/// The change that kills a player, through the same path as `set-health` 0.
pub(crate) fn killed() -> BodyChange {
    BodyChange::Vitals {
        health: Some(0.0),
        food: None,
        saturation: None,
        level: None,
        progress: None,
    }
}

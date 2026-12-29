//! A live player takes up what a change of its data changed.

use crate::kernel::combat::Effects;
use crate::kernel::entities::act::killed;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::{ClientOp, PostEffectChange};
use crate::model::{GameMode, PlayerCommand, SavedPlayer};

impl State {
    /// Gives an online player what differs between `old` and `new`. The recipe book, the
    /// statistics and the last death stay as they are.
    pub(super) fn load_player_changes(
        &mut self,
        entity: EntityId,
        old: &SavedPlayer,
        new: &SavedPlayer,
    ) {
        self.load_player_body(entity, old, new);
        if new.items != old.items {
            self.load_player_items(entity, new);
        }
        if new.experience != old.experience {
            self.inventory(entity).experience = new.experience;
            self.send_experience(entity);
        }
        if new.mode != old.mode {
            self.apply_client(entity, ClientOp::GameMode(new.mode));
        }
        if new.tags != old.tags {
            self.entities.tags.replace(entity, &new.tags);
        }
        if new.post_effects != old.post_effects {
            let effects = PostEffectChange::Replace(new.post_effects.clone());
            self.apply_client(entity, ClientOp::PostEffects(effects));
        }
        if new.waypoint != old.waypoint {
            self.set_waypoint_icon(entity, new.waypoint.clone());
        }
        if new.respawn != old.respawn {
            let point = new.respawn.as_deref().cloned();
            self.rest.restore_point(entity, point);
        }
        self.load_player_place(entity, old, new);
    }

    fn load_player_body(&mut self, entity: EntityId, old: &SavedPlayer, new: &SavedPlayer) {
        // Before the health, which the maximum holds.
        if new.attributes != old.attributes {
            self.restore_attributes(entity, &new.attributes);
        }
        // Any other value than the one that was read is a change.
        let differs = |a: f32, b: f32| a.to_bits() != b.to_bits();
        let effects = new.effects != old.effects || differs(new.absorption, old.absorption);
        if effects {
            self.living(entity).effects = Effects::default();
            self.restore_effects(entity, &new.effects, new.absorption);
        }
        if effects || differs(new.health, old.health) {
            if new.health <= 0.0 {
                self.change_body(entity, killed());
            } else {
                self.restore_health(entity, new.health);
                self.send_vitals(entity);
            }
        }
        if new.food != old.food {
            self.join_hunger(entity, Some(new.food));
        }
        if new.exposure != old.exposure {
            self.join_exposure(entity, Some(new.exposure));
        }
    }

    fn load_player_items(&mut self, entity: EntityId, new: &SavedPlayer) {
        let inventory = self.inventory(entity);
        // The crafting grid, the first five slots, is not saved and stays.
        inventory.own.iter_mut().skip(5).for_each(|s| *s = None);
        inventory.ender.fill(None);
        inventory.restore(&new.items);
        let selected = inventory.selected;
        self.send_command(entity, PlayerCommand::HeldSlot(selected));
        self.show_window(entity);
    }

    fn load_player_place(&mut self, entity: EntityId, old: &SavedPlayer, new: &SavedPlayer) {
        let moved = new.position.map(f64::to_bits) != old.position.map(f64::to_bits)
            || new.rotation.map(f32::to_bits) != old.rotation.map(f32::to_bits)
            || new.dimension != old.dimension;
        if moved {
            let to = Some(new.dimension.clone());
            self.put_at(entity, to, new.position, new.rotation);
        }
        // Creative and spectator may fly; the client decides nothing here.
        let may = matches!(new.mode, GameMode::Creative | GameMode::Spectator);
        if new.flying != old.flying
            && let Some(mut abilities) = self.worlds.client_of(entity).map(|c| c.abilities)
            && (abilities.may_fly || may)
        {
            abilities.flying = new.flying;
            self.apply_client(entity, ClientOp::Abilities(abilities));
        }
    }
}

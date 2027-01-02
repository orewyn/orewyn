//! A player joins: their entity is made and what was saved of them comes back.

use crate::model::{ConnectionInfo, Input, Notice, PlayerCommand, PlayerProfile, SavedPlayer};

use crate::kernel::due::Held;
use crate::kernel::players::{CONNECTION, PROFILE, connection_row, profile_row};
use crate::kernel::tick::State;

impl State {
    /// Makes a player of a login that reached play.
    pub(super) fn join(
        &mut self,
        profile: PlayerProfile,
        connection: &ConnectionInfo,
        saved: Option<SavedPlayer>,
        commands: tokio::sync::mpsc::Sender<PlayerCommand>,
    ) {
        // The old connection of the same player is saved before it is read.
        self.stow(profile.uuid);
        self.say_goodbye(profile.uuid);
        self.save_leaving(profile.uuid);
        let saved = saved.or_else(|| self.load_player(profile.uuid));
        self.note(|| Input::Joined {
            profile: profile.clone(),
            connection: connection.clone(),
            saved: saved.clone().map(Box::new),
        });
        self.remember_name(&profile);
        // The edge ends the old connection first; this is a late leave.
        if let Some(old) = self.players.remove(&profile.uuid) {
            self.relist_players();
            self.notify_presence(old, Notice::Left);
            self.remove_player(old);
            self.tracking.disguises.forget(profile.uuid);
        }
        let entity = self.store.spawn();
        let _ = self.store.set(entity, PROFILE, &profile_row(&profile));
        let row = connection_row(connection, self.tick);
        let _ = self.store.set(entity, CONNECTION, &row);
        let _ = self.handles.ensure(entity);
        self.players.insert(profile.uuid, entity);
        self.relist_players();
        self.worlds.set_online(profile.uuid, true);
        self.clients.insert(entity, commands);
        // Before every other command: see `join_last_death`.
        let died = saved.as_ref().and_then(|s| s.last_death.as_deref());
        self.join_last_death(entity, died);
        self.places.release(profile.uuid);
        self.enter_default(entity);
        self.worlds.set_client(entity, |r| {
            r.name.clone_from(&profile.name);
            r.info = connection.client.clone();
            r.operator = connection.operator;
            r.address = Some(connection.remote_ip);
        });
        self.settle_view(entity);
        self.place_at_spawn(entity);
        // Before the command tree is sent: it is empty while the player waits.
        self.wait_for_permissions(entity);
        self.addresses.insert(entity, connection.remote_ip);
        if let Some(saved) = &saved {
            self.restore_player(entity, saved);
        }
        self.join_game_mode(entity, saved.is_some());
        if let Some(saved) = &saved {
            self.join_vehicle(entity, saved);
        }
        self.send_post_effects(entity);
        if saved.is_none() {
            self.spread_joined(entity);
        }
        // A proxy's login packet has the distance that its game instance started with.
        if self.play.distance_changed {
            self.owe(entity, Held::SimulationDistance);
        }
        self.join_tags(entity);
        self.join_inventory(entity, saved.as_ref());
        self.join_hunger(entity, saved.as_ref().map(|s| s.food));
        self.show_difficulty(entity);
        self.join_exposure(entity, saved.as_ref().map(|s| s.exposure));
        self.join_shoulders(entity, saved.as_ref().map(|s| &s.shoulders));
        self.join_statistics(entity, profile.uuid, saved.as_ref());
        self.join_advancements(entity, profile.uuid);
        self.send_tree(entity);
        self.join_links(entity);
        self.join_nicknames(entity, &profile.name);
        self.join_scoreboard(entity);
        self.notify_presence(entity, Notice::Joined);
        if saved.is_some_and(|s| s.health <= 0.0) {
            self.respawn_joined(entity);
        }
        let player = self.handles.ensure(entity);
        self.pending_joins
            .push(crate::kernel::events::wire::JoinInfo { player, profile });
    }
}

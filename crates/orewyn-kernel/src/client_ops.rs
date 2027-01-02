//! Applies the client changes that plugins asked for
//! ([ADR-0089](../../../docs/adr/ADR-0089-host-clients-and-the-setback-rule.md)).

use crate::model::particles::{ParticleData, VibrationTarget};
use crate::model::{Abilities, CombatCommand, DismountReason, GameMode, PlayerCommand, SoundFrom};
use uuid::Uuid;

mod turn;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::{ClientOp, NpcKey, PostEffectChange, SoundSource};

/// Vanilla's entity event of the portal particles of a teleport.
const TELEPORTED: i8 = 46;

impl State {
    /// Points a plugin's vibration at the entity that has its UUID. The client is sent the
    /// entity's ID; a UUID that nobody has stays, and the edge leaves the particle out.
    fn aim(&self, command: &mut PlayerCommand) {
        let styles = match command {
            PlayerCommand::Particle { style, .. } => std::slice::from_mut(style),
            PlayerCommand::Particles(batch) => &mut *batch.styles,
            _ => return,
        };
        for style in styles {
            if let ParticleData::Vibration { to, .. } = &mut style.data
                && let VibrationTarget::Uuid { uuid, y_offset } = *to
                && let Some(id) = self.any_by_uuid(Uuid::from_u128(uuid))
            {
                *to = VibrationTarget::Entity { id: id.0, y_offset };
            }
        }
    }

    /// Applies one change: updates what plugins read, then tells the client.
    pub(crate) fn apply_client(&mut self, entity: EntityId, op: ClientOp) {
        if !self.clients.contains_key(&entity) {
            return;
        }
        let command = match op {
            ClientOp::Kick(reason) => PlayerCommand::Kick(reason),
            ClientOp::Disconnect(reason) => PlayerCommand::Disconnect(reason),
            ClientOp::Teleport { position, rotation } => {
                // As vanilla: a teleport ends a spectator's view through an entity.
                self.stop_camera(entity);
                // As vanilla: a teleport takes a rider off its vehicle.
                self.unseat_player(entity, DismountReason::Teleport);
                // The kernel's position is the target from this tick on.
                let finite = position.iter().all(|v| v.is_finite())
                    && rotation.iter().all(|v| v.is_finite());
                if let (Some(old), true) = (self.activity.positions.get(&entity).copied(), finite) {
                    self.set_position(entity, old.moved(Some(position), Some(rotation)));
                }
                self.player_teleported(entity);
                self.forget_fall(entity);
                self.play.floating.remove(&entity);
                PlayerCommand::Teleport { position, rotation }
            }
            ClientOp::Turn(ask) => return self.turn_view(entity, ask),
            ClientOp::Camera(target) => return self.set_camera(entity, target),
            ClientOp::ViewDistance { plugin, chunks } => {
                return self.ask_view(entity, &plugin, chunks);
            }
            ClientOp::GameMode(mode) => self.set_mode(entity, mode),
            ClientOp::Show(mut command) => {
                self.aim(&mut command);
                match self.plugin_menu(entity, command) {
                    Some(command) => command,
                    None => return,
                }
            }
            ClientOp::Totem(item) => return self.send_totem(entity, item),
            ClientOp::TeleportParticles => return self.show_teleport(entity),
            ClientOp::Station(station) => return self.open_station(entity, station),
            ClientOp::Trades(menu) => return self.open_shop(entity, *menu),
            ClientOp::Book(pages) => return self.open_book(entity, pages),
            ClientOp::SignEditor {
                plugin,
                number,
                lines,
            } => return self.open_virtual_editor(entity, plugin, number, *lines),
            ClientOp::PostEffects(change) => return self.change_post_effects(entity, change),
            ClientOp::Waypoint(icon) => return self.set_waypoint_icon(entity, *icon),
            ClientOp::Body(change) => return self.change_body(entity, change),
            ClientOp::Rest(change) => return self.change_rest(entity, change),
            ClientOp::Permissions(entries) => return self.permissions_asked(entity, entries),
            ClientOp::Bite(baited) => return self.bait_line(entity, baited.map(|b| *b)),
            ClientOp::Statistic {
                kind,
                key,
                value,
                add,
            } => return self.change_statistic(entity, kind, &key, value, add),
            ClientOp::Advancement {
                id,
                criterion,
                grant,
            } => return self.change_advancement(entity, &id, criterion.as_deref(), grant),
            ClientOp::Recipe { name, give } => {
                return self.change_recipes(entity, &name, give);
            }
            ClientOp::Deed(deed) => return self.deed(entity, || *deed),
            ClientOp::VillagerTrade(v, i) => return self.traded_elsewhere(entity, v, i),
            ClientOp::Sheared(mob, item) => return self.sheared_elsewhere(entity, mob, item),
            ClientOp::Handover(h, m, i) => return self.handover_elsewhere(entity, h, m, i),
            ClientOp::AllayDrop(pos, item) => return self.allay_drop_elsewhere(entity, pos, item),
            ClientOp::CuredZombieVillager { zombie, villager } => {
                return self.cured_elsewhere(entity, zombie, villager);
            }
            ClientOp::Bloomed(mob) => return self.bloomed_elsewhere(entity, mob),
            ClientOp::Sound(source, sound) => match self.sound_entity(entity, &source) {
                Some(uuid) => PlayerCommand::Sound(SoundFrom::Entity(uuid), sound),
                // Nothing to follow: the player left, or there is no such NPC.
                None => return,
            },
            ClientOp::Abilities(abilities) => self.set_abilities(entity, abilities),
        };
        self.send_command(entity, command);
    }

    /// The game mode that a plugin gives, with the abilities that vanilla gives it.
    fn set_mode(&mut self, entity: EntityId, mode: GameMode) -> PlayerCommand {
        let abilities = Abilities::of(mode);
        self.worlds.set_client(entity, |row| {
            row.mode = mode;
            row.abilities = abilities;
        });
        PlayerCommand::GameMode(mode, abilities)
    }

    fn change_post_effects(&mut self, entity: EntityId, change: PostEffectChange) {
        let mut changed = false;
        self.worlds.set_client(entity, |row| {
            changed = change.apply(&mut row.post_effects);
        });
        if changed {
            self.send_post_effects(entity);
        }
    }

    /// Tells a client the post effects on its screen: after each change, and whenever it
    /// starts over, which drops them.
    pub(crate) fn send_post_effects(&mut self, entity: EntityId) {
        if let Some(row) = self.worlds.client_of(entity) {
            self.send_command(entity, PlayerCommand::PostEffects(row.post_effects));
        }
    }

    fn set_abilities(&mut self, entity: EntityId, abilities: Abilities) -> PlayerCommand {
        self.worlds.set_client(entity, |r| r.abilities = abilities);
        PlayerCommand::Abilities(abilities)
    }

    /// The player's own client is told, and those who see the player.
    fn show_teleport(&mut self, id: EntityId) {
        let shown = CombatCommand::Status(TELEPORTED);
        self.send_command(id, PlayerCommand::Combat(shown));
        if let Some(world) = self.members.get(&id).cloned() {
            self.tracking.status(world, id, TELEPORTED);
        }
    }

    /// The UUID of the player or NPC that a sound for `listener` comes from.
    fn sound_entity(&self, listener: EntityId, source: &SoundSource) -> Option<Uuid> {
        match source {
            SoundSource::Player(source) => {
                let found = self.players.iter().find(|(_, e)| *e == source);
                found
                    .filter(|(_, e)| self.sees_entity(listener, **e))
                    .map(|(uuid, _)| *uuid)
            }
            SoundSource::Npc { plugin, number } => {
                let key = NpcKey {
                    plugin: plugin.clone(),
                    world: self.members.get(&listener)?.clone(),
                    number: *number,
                };
                self.seen_npc(listener, &key)
            }
        }
    }
}

//! What plugins asked of the worlds in a tick.

use std::collections::BTreeMap;

use crate::model::{PlayerCommand, RegionKey, WorldInfo};

use crate::kernel::events::wire::{ModeCause, Teleport, TeleportCause};
use crate::kernel::plugin::BusMessage;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::{ClientOp, Op, Sent};

impl State {
    /// Applies what plugins asked for in this tick, then delivers the bus
    /// messages to the copies for the next tick.
    pub(crate) fn apply_requests(&mut self) {
        let (ops, bus) = self.worlds.take();
        self.worlds.drop_fetched();
        self.apply_asked(ops);
        self.deliver_bus(bus);
    }

    /// Applies what plugins have asked for so far, in the middle of a tick. Their bus
    /// messages and the limits of the tick stay until [`Self::apply_requests`].
    pub(crate) fn apply_ops(&mut self) {
        // What a plugin that is turned off has asked for goes first.
        self.settle_traps();
        let ops = self.worlds.take_ops();
        if !ops.is_empty() {
            self.apply_asked(ops);
        }
    }

    fn apply_asked(&mut self, ops: Vec<Op>) {
        let mut before = crate::kernel::inventory::Before::default();
        // Before the writes of this tick, which come after these.
        self.write_held();
        let mut players = BTreeMap::<_, Vec<_>>::new();
        for op in ops {
            match op {
                Op::Create { id, spawn, from } => {
                    self.create_temporary(&WorldInfo { id, spawn }, &from);
                }
                Op::Saved(op) => self.apply_saved(&op),
                Op::Reset { world } => self.reset_world(&world),
                Op::Setting { world, setting } => self.apply_setting(&world, setting),
                Op::SaveTemplate { world, id, path } => self.save_template(&world, &id, &path),
                Op::SaveWorld { world } => self.save_world(&world),
                Op::LoadStored { world, chunks } => self.load_stored(&world, &chunks),
                Op::Export { world, request } => self.export_world(&world, request),
                op @ Op::ChunkTicket { .. } => self.apply_chunk_ticket(op),
                Op::Unload { id } => self.unload_world(&id),
                Op::Move { entity, world, at } => self.move_asked(entity, &world, at),
                op @ (Op::SetBlocks(..)
                | Op::SetBlockEntities(..)
                | Op::Cause(..)
                | Op::RestoreEntities { .. }
                | Op::RemoveRestored(..)) => {
                    self.blocks_asked(op);
                }
                Op::Data(write) => self.write_data(write),
                Op::WorldData(write) => self.write_world_data(&write),
                Op::EntityData(write) => self.write_entity_data(&write),
                Op::PlayerData(write) => players.entry(write.player).or_default().push(write),
                Op::Inventory { entity, op } => self.apply_inventory(&mut before, entity, op),
                Op::Container { world, pos, slots } => {
                    self.apply_container(&mut before, &world, pos, slots.as_deref());
                }
                Op::Wake {
                    plugin,
                    world,
                    region,
                } => self.wake(plugin, world, region),
                Op::Fetch(fetch) => self.fetch_chunks(fetch),
                Op::Message { entity, text } => {
                    if self.clients.contains_key(&entity) {
                        self.send_command(entity, PlayerCommand::Message(text));
                    }
                }
                op @ (Op::ConsoleAnswer { .. } | Op::CommandResult(..) | Op::Suggest { .. }) => {
                    self.answered(op);
                }
                Op::Client { entity, op } => self.client_asked(entity, op),
                op @ Op::Placeholder { .. } => self.placeholder_asked(op),
                op @ (Op::ServerLinks { .. } | Op::ResourcePack { .. }) => self.apply_offer(op),
                Op::Npc { key, npc } => self.apply_npc(key, npc),
                Op::NpcChange { key, change } => self.change_npc(&key, change),
                Op::Tab { plugin, change } => self.apply_tab(&plugin, change),
                Op::Fake(request) => self.apply_fake(request),
                Op::Hidden { plugin, change } => self.apply_hidden(&plugin, change),
                Op::Entity(op) => self.apply_entity(op),
                Op::PluginEntity { key, change } => self.apply_plugin_entity(key, change),
            }
        }
        self.write_player_data(players);
        // After the answers of this tick, which the ops above hold.
        self.finish_console_commands();
    }

    /// Puts the bus messages of this tick into the inboxes of the copies that they are for.
    fn deliver_bus(&mut self, mut bus: Vec<Sent>) {
        crate::kernel::worlds::sort_bus(&mut bus);
        for m in bus {
            let to = self.absorbed_into(&m.to, m.to_region);
            let live = self.slots.iter().any(|s| {
                s.on && s.id().as_str() == m.plugin
                    && s.world.as_deref() == Some(m.to.as_str())
                    && s.region.map_or(0, |r| r.0) == to
            });
            if live {
                self.inboxes
                    .entry((m.plugin, m.to, to))
                    .or_default()
                    .push(BusMessage {
                        from: m.from,
                        from_region: (m.from_region != 0).then_some(RegionKey(m.from_region)),
                        seq: m.seq,
                        payload: m.payload,
                    });
            } else {
                tracing::warn!(
                    plugin.id = %m.plugin,
                    minecraft.world.id = %m.to,
                    minecraft.world.region.id = m.to_region,
                    "a bus message was dropped: no copy runs there"
                );
            }
        }
    }
}

impl State {
    /// A placeholder that a plugin asked for, unless the player left or the plugin stopped.
    fn placeholder_asked(&mut self, op: Op) {
        if let Op::Placeholder {
            plugin,
            entity,
            name,
            value,
        } = op
            && self.clients.contains_key(&entity)
            && self.plugin_runs(&plugin)
        {
            self.worlds.apply_placeholder(&plugin, entity, &name, value);
        }
    }

    /// A change of a client that a plugin asked for, after its event if one is watched.
    fn client_asked(&mut self, player: EntityId, op: ClientOp) {
        match op {
            ClientOp::Teleport { position, rotation } => {
                if let Some(world) = self.members.get(&player).cloned() {
                    let to = Teleport {
                        world,
                        position,
                        rotation,
                        cause: TeleportCause::Plugin,
                        moves: false,
                    };
                    self.ask_teleport(player, to);
                }
            }
            ClientOp::GameMode(mode) => self.ask_game_mode(player, mode, ModeCause::Plugin),
            ClientOp::Abilities(abilities) => self.ask_abilities(player, abilities),
            op => self.apply_client(player, op),
        }
    }

    /// A move that a plugin asked for: to the spawn point, or to a position of a world that
    /// is there, keeping the player's look.
    fn move_asked(&mut self, player: EntityId, world: &str, at: Option<[f64; 3]>) {
        match at {
            Some(at) if self.worlds.row(world).is_some() => {
                let look = self
                    .parts
                    .positions
                    .get(&player)
                    .map_or([0.0, 0.0], |p| [p.yaw, p.pitch]);
                let to = Teleport {
                    world: world.to_owned(),
                    position: at,
                    rotation: look,
                    cause: TeleportCause::Plugin,
                    moves: true,
                };
                self.ask_teleport(player, to);
            }
            Some(_) => {}
            None => self.move_player(player, world),
        }
    }
}

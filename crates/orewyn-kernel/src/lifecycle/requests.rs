//! What plugins asked of the worlds in a tick.

use std::collections::BTreeMap;

use crate::kernel::InstanceOp;
use crate::kernel::events::wire::{ModeCause, Teleport, TeleportCause};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::{ClientOp, Op};

impl State {
    /// Applies what plugins asked for in this tick.
    pub(crate) fn apply_requests(&mut self) {
        let mut ops = std::mem::take(&mut self.backlog);
        ops.extend(self.worlds.take());
        self.apply_asked(ops);
    }

    /// Applies what plugins have asked for so far, in the middle of a tick.
    /// The limits of the tick stay until [`Self::apply_requests`].
    pub(crate) fn apply_ops(&mut self) {
        self.apply_ops_up_to(usize::MAX);
    }

    /// As [`Self::apply_ops`], with at most `limit` changes of each plugin. The rest waits
    /// for the next point.
    pub(crate) fn apply_ops_up_to(&mut self, limit: usize) {
        // What a plugin that is turned off has asked for goes first.
        self.settle_traps();
        let mut ops = std::mem::take(&mut self.backlog);
        ops.extend(self.worlds.take_ops());
        if limit < usize::MAX {
            let mut taken = BTreeMap::<String, usize>::new();
            let (now, later) = ops.into_iter().partition(|(by, _)| {
                let n = taken.entry(by.clone()).or_default();
                *n += 1;
                *n <= limit
            });
            ops = now;
            self.backlog = later;
        }
        if !ops.is_empty() {
            self.apply_asked(ops);
        }
    }

    fn apply_asked(&mut self, ops: Vec<(String, Op)>) {
        let mut before = crate::kernel::inventory::Before::default();
        // Before the writes of this tick, which come after these.
        self.write_held();
        let mut players = BTreeMap::<_, Vec<_>>::new();
        let mut lines = Vec::new();
        let mut scores = Vec::new();
        let mut saves = Vec::new();
        // The plugin of a line that runs now, which these ops are part of.
        let outer = std::mem::take(&mut self.asked.by);
        for (by, op) in ops {
            self.asked.by = by;
            match op {
                Op::Create { info, from } => self.create_temporary(&info, &from),
                Op::Saved(op) => self.apply_saved(&op),
                Op::Reset { world } => self.reset_world(&world),
                Op::Setting { world, setting } => self.apply_setting(&world, setting),
                Op::DefaultGameMode(mode) => self.set_default_game_mode(mode),
                Op::SaveTemplate { world, id, path } => self.save_template(&world, &id, &path),
                Op::SaveWorld { world } => self.save_world(&world),
                Op::LoadStored { world, chunks } => self.load_stored(&world, &chunks),
                Op::Export { world, request } => self.export_world(&world, request),
                Op::ChunkTicket(ask) => self.apply_chunk_ticket(ask),
                Op::Unload(id) => self.unload_world(&id),
                Op::Move { entity, world, at } => self.move_asked(entity, &world, at),
                op @ (Op::SetBlocks(..)
                | Op::SetBiomes(..)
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
                Op::Inventory(entity, op) => self.apply_inventory(&mut before, entity, op),
                Op::Container { world, pos, slots } => {
                    self.apply_container(&mut before, &world, pos, slots.as_deref());
                }
                Op::FillLoot(fill) => self.fill_asked(*fill),
                Op::Wake(plugin) => self.wake(plugin),
                Op::Access(call) => self.access_asked(*call),
                Op::WorldSound(s) => self.play_named_except(&s.world, s.at, &s.sound, s.except),
                Op::Instance(InstanceOp::Save(ticket)) => {
                    saves.push((self.asked.by.clone(), ticket));
                }
                Op::Instance(op) => self.operate_asked(op),
                Op::Scoreboard(change) => self.change_scoreboard(*change, &mut scores),
                Op::Fetch(fetch) => self.fetch_chunks(fetch),
                Op::Points(op) => self.points_asked(op),
                Op::Nbt(call) => self.nbt_call(*call),
                Op::ItemSlots(call) => self.item_slots_call(*call),
                Op::Tell { entity, command } => self.send_to(entity, *command),
                op @ (Op::Console { .. } | Op::CommandSuccess(_) | Op::Suggest { .. }) => {
                    self.answered(op);
                }
                Op::Client { entity, op } => self.client_asked(entity, op),
                op @ Op::Placeholder { .. } => self.placeholder_asked(op),
                Op::Run(line) => lines.push(line),
                Op::Test(ask) => self.test_asked(ask),
                op @ (Op::ServerLinks { .. } | Op::ResourcePack { .. }) => self.apply_offer(op),
                Op::ChatWords(player) => self.chat_words_changed(player),
                Op::Npc { key, npc } => self.apply_npc(key, npc),
                Op::NpcChange { key, change } => self.change_npc(&key, change),
                Op::Map(ask) => self.apply_map(ask),
                Op::Fake(request) => self.apply_fake(request),
                op @ (Op::Tab { .. } | Op::Hidden { .. } | Op::Profile(_) | Op::Disguise(_)) => {
                    self.apply_seen(op);
                }
                Op::Entity(op) => self.apply_entity(op),
                Op::PluginEntity { key, change } => self.apply_plugin_entity(key, change),
            }
        }
        self.asked.by = outer;
        self.write_player_data(players);
        self.tell_scoreboard(&scores);
        // One save for all that asked, with the writes above in it.
        self.save_asked(saves);
        // After the changes that the same calls asked for, in the order asked.
        self.run_all_asked(&lines);
        // After the answers of this tick, which the ops above hold. A line that a plugin
        // runs applies what it asks for while the command that asked still waits.
        if self.asked.idle() {
            self.finish_console_commands();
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
                        seamless: false,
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
    fn move_asked(
        &mut self,
        player: EntityId,
        world: &str,
        (at, seamless): (Option<[f64; 3]>, bool),
    ) {
        match at {
            Some(at) if self.worlds.row(world).is_some() => {
                let look = self
                    .activity
                    .positions
                    .get(&player)
                    .map_or([0.0, 0.0], |p| [p.yaw, p.pitch]);
                let to = Teleport {
                    world: world.to_owned(),
                    position: at,
                    rotation: look,
                    cause: TeleportCause::Plugin,
                    moves: true,
                    seamless,
                };
                self.ask_teleport(player, to);
            }
            Some(_) => {}
            None => self.move_player(player, world),
        }
    }

    /// A change of how clients see players and entities.
    fn apply_seen(&mut self, op: Op) {
        match op {
            Op::Tab { plugin, change } => self.apply_tab(&plugin, change),
            Op::Hidden { plugin, change } => self.apply_hidden(&plugin, change),
            Op::Profile(ask) => self.apply_profile(&ask.plugin, ask.entity, ask.change),
            Op::Disguise(change) => self.apply_disguise(change),
            _ => {}
        }
    }
}

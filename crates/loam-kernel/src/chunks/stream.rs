//! Which chunks each client has been told about, and what to send next.

use std::collections::BTreeSet;

use loam_model::PlayerCommand;
use loam_world::ChunkPos;

use super::state::chunk_of;
use crate::store::EntityId;
use crate::tick::State;

/// The most chunks that one tick queues for a client. The edge paces what it sends by the
/// client's rate; this bounds what waits in the queue.
const PER_TICK: usize = 32;

/// What one client has been sent.
#[derive(Default)]
pub(crate) struct Stream {
    world: String,
    center: Option<ChunkPos>,
    sent: BTreeSet<ChunkPos>,
}

impl State {
    /// Sends these chunks of a world again, or all of them, to the clients that have them.
    pub(crate) fn resend_chunks(&mut self, world: &str, only: Option<&[ChunkPos]>) {
        for stream in self.streams.values_mut().filter(|s| s.world == world) {
            match only {
                Some(chunks) => chunks.iter().for_each(|p| {
                    stream.sent.remove(p);
                }),
                None => stream.sent.clear(),
            }
        }
    }

    fn push(&mut self, entity: EntityId, command: PlayerCommand) -> bool {
        self.tee(|| match &command {
            PlayerCommand::Chunks(c) => {
                let at: Vec<_> = c.iter().map(|c| (c.pos.x, c.pos.z)).collect();
                format!("chunks {entity:?} {at:?}")
            }
            other => format!("command {entity:?} {other:?}"),
        });
        self.clients
            .get(&entity)
            .is_some_and(|tx| tx.try_send(command).is_ok())
    }

    /// Queues the chunks that each client has not seen and forgets the ones that left its view.
    pub(crate) fn stream_chunks(&mut self) {
        self.streams.retain(|e, _| self.clients.contains_key(e));
        let entities: Vec<EntityId> = self.clients.keys().copied().collect();
        for entity in entities {
            let Some(world) = self.members.get(&entity).cloned() else {
                continue;
            };
            let Some(pos) = self.parts.positions.get(&entity).copied() else {
                continue;
            };
            let Some(chunks) = self.chunks.get(&world) else {
                self.streams.remove(&entity);
                continue;
            };
            let view = i32::try_from(chunks.view_distance()).unwrap_or(i32::MAX / 4);
            let here = chunk_of(pos.x, pos.z);
            let stream = self.streams.entry(entity).or_default();
            if stream.world != world {
                *stream = Stream {
                    world,
                    ..Stream::default()
                };
            }
            let in_view =
                |p: &ChunkPos| (p.x - here.x).abs() <= view && (p.z - here.z).abs() <= view;
            let gone: Vec<ChunkPos> = stream
                .sent
                .iter()
                .filter(|p| !in_view(p) || chunks.full(**p).is_none())
                .copied()
                .collect();
            let mut fresh: Vec<ChunkPos> = Vec::new();
            for dz in -view..=view {
                for dx in -view..=view {
                    let p = ChunkPos {
                        x: here.x + dx,
                        z: here.z + dz,
                    };
                    if !stream.sent.contains(&p) && chunks.full(p).is_some() {
                        fresh.push(p);
                    }
                }
            }
            fresh.sort_by_key(|p| {
                let (dx, dz) = (i64::from(p.x - here.x), i64::from(p.z - here.z));
                (dx * dx + dz * dz, *p)
            });
            fresh.truncate(PER_TICK);
            let batch: Vec<_> = fresh.iter().filter_map(|p| chunks.full(*p)).collect();
            let moved = stream.center != Some(here);
            stream.center = Some(here);
            for p in &gone {
                stream.sent.remove(p);
            }
            stream.sent.extend(fresh);
            if moved {
                self.push(
                    entity,
                    PlayerCommand::ViewCenter {
                        x: here.x,
                        z: here.z,
                    },
                );
            }
            if !gone.is_empty() {
                let gone = gone.iter().map(|p| (p.x, p.z)).collect();
                self.push(entity, PlayerCommand::Forget(gone));
            }
            if !batch.is_empty() {
                self.push(entity, PlayerCommand::Chunks(batch));
            }
        }
    }
}

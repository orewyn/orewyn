//! Which chunks each client has been told about, and what to send next.
//!
//! A client whose view did not move only looks at the chunks that changed in the tick, so a
//! player who stands still costs next to nothing.

use std::collections::BTreeSet;

use crate::model::PlayerCommand;
use orewyn_shared::world::ChunkPos;

use super::state::{Reports, chunk_of};
use super::world::{Report, WorldChunks};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The most chunks that one tick queues for a client. The edge paces what it sends by the
/// client's rate; this bounds what waits in the queue.
const PER_TICK: usize = 32;

/// What one client has been sent.
#[derive(Default)]
pub(crate) struct Stream {
    world: String,
    center: Option<ChunkPos>,
    /// Whether the client's queue has not taken `center`. No chunk goes before it does, since
    /// the client ignores one outside the view it knows.
    center_due: bool,
    /// Chunks that the client holds and has to forget, until its queue takes that.
    forget: BTreeSet<ChunkPos>,
    sent: BTreeSet<ChunkPos>,
    /// Chunks in view that are at `full` and that the client has not got as they are now. One
    /// in `sent` too is held by the client, with a change that did not fit in its queue.
    waiting: BTreeSet<ChunkPos>,
}

/// Whether `p` is in the view square around `center`.
fn in_view(center: ChunkPos, view: i32, p: ChunkPos) -> bool {
    (p.x - center.x).abs() <= view && (p.z - center.z).abs() <= view
}

impl Stream {
    /// Moves the view to `here`, takes in what changed, and picks the chunks to send.
    fn update(
        &mut self,
        here: ChunkPos,
        chunks: &WorldChunks,
        changed: Option<&Report>,
    ) -> Vec<ChunkPos> {
        let view = i32::try_from(chunks.view_distance()).unwrap_or(i32::MAX / 4);
        if self.center != Some(here) {
            self.look(here, view, chunks);
        }
        if let Some(report) = changed {
            let ready = report.ready.iter().copied();
            self.waiting
                .extend(ready.filter(|p| in_view(here, view, *p) && !self.sent.contains(p)));
            for p in &report.unloaded {
                self.waiting.remove(p);
                if in_view(here, view, *p) && self.sent.remove(p) {
                    self.forget.insert(*p);
                }
            }
        }
        self.next(here)
    }

    /// Takes in a new view centre: the sent chunks that left the view are to be forgotten,
    /// and the ready ones that are new in it wait.
    fn look(&mut self, here: ChunkPos, view: i32, chunks: &WorldChunks) {
        self.center = Some(here);
        self.center_due = true;
        let forget = &mut self.forget;
        self.sent.retain(|p| {
            let stays = in_view(here, view, *p);
            if !stays {
                forget.insert(*p);
            }
            stays
        });
        self.waiting
            .retain(|p| self.sent.contains(p) && in_view(here, view, *p));
        for z in here.z - view..=here.z + view {
            for x in here.x - view..=here.x + view {
                let p = ChunkPos { x, z };
                if !self.sent.contains(&p) && chunks.full(p).is_some() {
                    self.waiting.insert(p);
                }
            }
        }
    }

    /// The waiting chunks nearest to `here`, at most [`PER_TICK`]. They wait until
    /// [`Self::delivered`].
    fn next(&self, here: ChunkPos) -> Vec<ChunkPos> {
        if self.waiting.is_empty() {
            return Vec::new();
        }
        let mut fresh: Vec<ChunkPos> = self.waiting.iter().copied().collect();
        fresh.sort_by_key(|p| {
            let (dx, dz) = (i64::from(p.x - here.x), i64::from(p.z - here.z));
            (dx * dx + dz * dz, *p)
        });
        fresh.truncate(PER_TICK);
        fresh
    }

    /// Notes that the chunks are in the client's queue.
    fn delivered(&mut self, chunks: &[ChunkPos]) {
        for p in chunks {
            self.waiting.remove(p);
            // A forget that is still due must not take away what was sent after it.
            self.forget.remove(p);
        }
        self.sent.extend(chunks);
    }
}

impl Stream {
    /// Whether this client has been sent the chunk of a world.
    pub(crate) fn sees(&self, world: &str, pos: ChunkPos) -> bool {
        self.world == world && self.sent.contains(&pos)
    }

    /// Sends a chunk that the client holds again, as it is by then.
    pub(crate) fn resend(&mut self, pos: ChunkPos) {
        if self.sent.contains(&pos) {
            self.waiting.insert(pos);
        }
    }
}

impl State {
    /// Looks at every view again, for a new view distance, which every client is to be told.
    pub(crate) fn show_view_distance(&mut self) {
        for stream in self.streams.values_mut() {
            stream.center = None;
        }
        self.play.view_due = self.clients.keys().copied().collect();
    }

    /// Queues the view distance if it is due, and keeps it due if it does not fit.
    /// Whether the client has it, so that chunks of its view may follow.
    fn tell_view_distance(&mut self, entity: EntityId) -> bool {
        if !self.play.view_due.contains(&entity) {
            return true;
        }
        let view = self.player_settings.view_distance;
        let told = self.push(entity, PlayerCommand::ViewDistance(view));
        if told {
            self.play.view_due.remove(&entity);
        }
        told
    }

    /// Sends every chunk of a world again to the clients that have it.
    pub(crate) fn resend_world(&mut self, world: &str) {
        for stream in self.streams.values_mut().filter(|s| s.world == world) {
            stream.sent.clear();
            stream.waiting.clear();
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
        self.send_noted(entity, command)
    }

    /// Queues the view centre and the forgets that are due, and keeps what does not fit.
    /// Whether the client has the centre, so that chunks may follow.
    fn tell_view(&mut self, entity: EntityId) -> bool {
        let Some(stream) = self.streams.get(&entity) else {
            return false;
        };
        let center = stream.center.filter(|_| stream.center_due);
        let gone: Vec<_> = stream.forget.iter().map(|p| (p.x, p.z)).collect();
        let centred =
            center.is_none_or(|p| self.push(entity, PlayerCommand::ViewCenter { x: p.x, z: p.z }));
        let forgot = !gone.is_empty() && self.push(entity, PlayerCommand::Forget(gone));
        if let Some(stream) = self.streams.get_mut(&entity) {
            stream.center_due = !centred;
            if forgot {
                stream.forget.clear();
            }
        }
        centred
    }

    /// Queues the chunks that each client has not seen and forgets the ones that left its view.
    /// `changed` is what the chunks of each world did in this tick.
    pub(crate) fn stream_chunks(&mut self, changed: &Reports) {
        self.tell_fakes();
        self.streams.retain(|e, _| self.clients.contains_key(e));
        self.play.view_due.retain(|e| self.clients.contains_key(e));
        // Also for the players of a world without chunks.
        for entity in self.play.view_due.clone() {
            self.tell_view_distance(entity);
        }
        if self.chunks.is_empty() {
            return;
        }
        let entities: Vec<EntityId> = self.clients.keys().copied().collect();
        for entity in entities {
            let Some(world) = self.members.get(&entity) else {
                continue;
            };
            let Some(pos) = self.activity.positions.get(&entity) else {
                continue;
            };
            let Some(chunks) = self.chunks.get(world) else {
                self.streams.remove(&entity);
                continue;
            };
            let here = chunk_of(pos.x, pos.z);
            let changed_since_load = chunks.view_changed;
            let stream = self.streams.entry(entity).or_default();
            let entered = stream.world != *world;
            if entered {
                *stream = Stream {
                    world: world.clone(),
                    ..Stream::default()
                };
            }
            let fresh = stream.update(here, chunks, changed.get(world));
            let batch: Vec<_> = fresh.iter().filter_map(|p| chunks.full(*p)).collect();
            // A player who joined as the distance changed was told the old one.
            if changed_since_load && entered {
                self.play.view_due.insert(entity);
                self.tell_view_distance(entity);
            }
            if !self.play.view_due.contains(&entity)
                && self.tell_view(entity)
                && (batch.is_empty() || self.push(entity, PlayerCommand::Chunks(batch)))
                && let Some(stream) = self.streams.get_mut(&entity)
            {
                stream.delivered(&fresh);
            }
        }
    }
}

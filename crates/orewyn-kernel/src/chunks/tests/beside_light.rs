//! A block that changes while the chunk beside it is being lit.

use orewyn_model::clock::{Clock as _, SystemClock, sleep_blocking};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::provider::{NeighbourRef, WorldCtx};
use orewyn_shared::world::{Chunk, ChunkLight, ChunkPos, LightSection, SectionLight};

use super::mock::{Dark, Test};
use super::read_only::REPORT;
use super::{providers, settings, world};
use crate::kernel::chunks::WorldChunks;
use crate::kernel::replay::ChunkJobs;
use crate::kernel::tick::pool::Pool;
use crate::model::lighting::Lighting;

const HOME: ChunkPos = ChunkPos { x: 0, z: 0 };
const EAST: ChunkPos = ChunkPos { x: 1, z: 0 };
/// The block of the eastern chunk that the light at home comes from.
const LAMP: Pos = [16, -40, 0];

/// Lights a chunk as brightly as the state number of the lamp in its eastern neighbour. The
/// first time that it lights the chunk at home it says so, and waits for the test.
struct Lamp {
    met: AtomicBool,
    called: Mutex<Sender<()>>,
    open: Mutex<Receiver<()>>,
}

impl Lighting for Lamp {
    fn light(
        &self,
        ctx: &WorldCtx,
        chunk: &Chunk,
        near: &[NeighbourRef<'_>],
    ) -> Result<ChunkLight, String> {
        let [x, y, z] = LAMP;
        let lamp = near.iter().find_map(|n| n.chunk.block(x, y, z));
        if chunk.pos == HOME && !self.met.swap(true, Ordering::Relaxed) {
            let _ = self.called.lock().unwrap().send(());
            let _ = self.open.lock().unwrap().recv();
        }
        let level = u8::try_from(lamp.unwrap_or(0)).unwrap_or(0);
        let mut light = Dark.light(ctx, chunk, &[])?;
        light.block.fill(SectionLight::Uniform(level));
        Ok(light)
    }

    fn update(&self, _: &[&Chunk], _: &[Pos]) -> Vec<LightSection> {
        Vec::new()
    }
}

/// What a session did in one tick.
#[derive(Clone)]
struct Tick {
    viewer: ChunkPos,
    /// Whether the lamp was lit after the chunks moved.
    lamp: bool,
    jobs: ChunkJobs,
}

struct Session {
    chunks: WorldChunks,
    pool: Pool,
    ticks: Vec<Tick>,
    /// The block light at home after each tick.
    light: Vec<Option<u8>>,
}

impl Session {
    fn new() -> (Self, Receiver<()>, Sender<()>) {
        let (called, calls) = channel();
        let (opener, open) = channel();
        let mut p = providers(&Arc::new(Test { calls: 0.into() }), &Arc::default());
        p.lighting = Some(Arc::new(Lamp {
            met: AtomicBool::new(false),
            called: Mutex::new(called),
            open: Mutex::new(open),
        }));
        let mut s = settings();
        s.beside_ticks = true;
        s.view_distance = 0;
        s.blocks = orewyn_shared::world::BlockRegistry::from_report(REPORT)
            .ok()
            .map(Arc::new);
        let session = Self {
            chunks: world(p, s),
            pool: Pool::single(),
            ticks: Vec::new(),
            light: Vec::new(),
        };
        (session, calls, opener)
    }

    fn tick(&mut self, viewer: ChunkPos, lamp: bool) {
        self.chunks.tick(&self.pool, &[viewer]);
        if lamp {
            assert!(self.chunks.set_block(LAMP, 1).is_some());
        }
        self.chunks.relight(&self.pool, true);
        let [_, y, _] = LAMP;
        let home = self.chunks.full(HOME);
        self.light
            .push(home.and_then(|c| c.light_at(false, 0, y, 0)));
        self.ticks.push(Tick {
            viewer,
            lamp,
            jobs: self.chunks.flights.log.clone(),
        });
    }

    fn until(&mut self, viewer: ChunkPos, done: impl Fn(&Self) -> bool) {
        let started = SystemClock.now();
        while !done(self) {
            assert!(
                SystemClock.since(started) < Duration::from_secs(30),
                "no end"
            );
            self.tick(viewer, false);
            sleep_blocking(Duration::from_millis(1));
        }
    }
}

fn recorded() -> Session {
    let (mut session, calls, open) = Session::new();
    session.until(EAST, |s| s.chunks.full(EAST).is_some());
    session.until(HOME, |_| calls.try_recv().is_ok());
    // The step has read the chunk to the east, where the lamp is still off.
    session.tick(HOME, true);
    drop(open);
    session.until(HOME, |s| s.chunks.full(HOME).is_some());
    session
}

#[test]
fn a_chunk_that_was_being_lit_gets_the_light_of_the_change() {
    let session = recorded();
    assert_eq!(session.light.last(), Some(&Some(1)));
}

#[test]
fn a_replay_of_it_gives_the_same_light_in_each_tick() {
    let session = recorded();
    let (mut replay, _calls, open) = Session::new();
    drop(open);
    for tick in &session.ticks {
        replay.chunks.replay_jobs(tick.jobs.clone());
        replay.tick(tick.viewer, tick.lamp);
    }
    assert_eq!(replay.light, session.light);
    let jobs = |s: &Session| s.ticks.iter().map(|t| t.jobs.clone()).collect::<Vec<_>>();
    assert_eq!(jobs(&replay), jobs(&session));
}

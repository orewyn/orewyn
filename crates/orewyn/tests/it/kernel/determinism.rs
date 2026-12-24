//! The same inputs give the same outputs on 1, 2, 4 and 8 workers.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::kernel::common;

use std::sync::atomic::AtomicU32;
use std::sync::{Arc, Mutex};

use common::{Native, manifest, parts_full, request};
use orewyn::kernel::replay::Stepper;
use orewyn::kernel::{
    CopyFactory, EventSettings, PluginInstance, ScopeContext, Sender, TickOutput, WorldPlugin,
    Worlds,
};
use orewyn::model::{Acted, ClientAction, Input, Movement, PlayerProfile, WorldSet};
use orewyn::plugin::WorldSelect;
use uuid::Uuid;

type Log = Arc<Mutex<Vec<String>>>;

/// Makes a region copy that logs what it gets and tells region 1 each tick.
struct Maker {
    log: Log,
    worlds: Arc<Mutex<Option<Arc<Worlds>>>>,
}

impl CopyFactory for Maker {
    fn start(&self, c: &ScopeContext) -> Result<Box<dyn PluginInstance>, String> {
        let log = Arc::clone(&self.log);
        let worlds = self.worlds.lock().unwrap().clone().unwrap();
        let world = c.world.clone();
        let region = c.region.map_or(0, |r| r.0);
        Ok(Box::new(Native {
            traps: Arc::new(AtomicU32::new(0)),
            handler: Box::new(move |i| {
                let rows: u32 = i.queries.iter().map(|q| q.rows).sum();
                let got: Vec<String> = i
                    .messages
                    .iter()
                    .map(|m| format!("{}:{}", m.from_region.map_or(0, |r| r.0), m.seq))
                    .collect();
                log.lock().unwrap().push(format!(
                    "tick {:04} region {region:03} rows {rows} got {got:?}",
                    i.tick
                ));
                let by = Sender {
                    plugin: "t:rd",
                    world: Some(&world),
                    region,
                };
                if region != 1 && rows > 0 {
                    let _ = worlds.bus_send_region(&by, 1, &i.tick.to_le_bytes());
                }
                Ok(TickOutput::default())
            }),
        }))
    }
}

fn who(n: usize) -> Uuid {
    Uuid::from_u128(u128::try_from(n).unwrap() + 1)
}

/// 24 players on a grid 600 blocks apart who then walk toward the origin;
/// returns what the copies saw and the digest of each tick.
fn scenario(workers: usize) -> (Vec<String>, Vec<u64>, Vec<Vec<String>>) {
    let log: Log = Arc::default();
    let m = manifest(
        "t:rd",
        "[scaling]\nsafe = [\"region\"]\n[permissions]\nrequest = [\"host:players/read\"]\n[queries.players]\nread = [\"host:player/profile\"]\n",
    );
    let late: Arc<Mutex<Option<Arc<Worlds>>>> = Arc::default();
    let maker = Maker {
        log: Arc::clone(&log),
        worlds: Arc::clone(&late),
    };
    let plugin = WorldPlugin::new(m, WorldSelect::All, Box::new(maker)).at_region();
    let (mut parts, link) = parts_full(
        Vec::new(),
        vec![plugin],
        WorldSet::default(),
        3,
        EventSettings::default(),
    );
    *late.lock().unwrap() = Some(Arc::clone(&parts.worlds));
    parts.config.workers = workers;
    parts.config.split_delay = 4;
    let mut stepper = Stepper::new(parts, true);
    let mut held = Vec::new();
    for n in 0..24 {
        held.push(link.feed(Input::Joined {
            profile: PlayerProfile {
                uuid: who(n),
                name: format!("p{n}"),
            },
            connection: request().connection,
            saved: None,
        }));
    }
    let (mut digests, mut outputs) = (Vec::new(), Vec::new());
    for tick in 0..60u32 {
        for n in 0..24usize {
            let col = f64::from(u32::try_from(n % 6).unwrap());
            let row = f64::from(u32::try_from(n / 6).unwrap());
            let (gx, gz) = (col * 600.0, row * 600.0);
            // Each player walks a little toward the origin, the others stay.
            let pull = if n % 3 == 0 {
                f64::from(tick) * 9.0
            } else {
                0.0
            };
            let at = [(gx - pull).max(0.0) + 0.5, 64.0, (gz - pull).max(0.0) + 0.5];
            link.acted(go(who(n), at));
        }
        let r = stepper.step().unwrap();
        digests.push(r.digest);
        outputs.push(r.outputs.unwrap_or_default());
    }
    let mut seen = log.lock().unwrap().clone();
    seen.sort();
    (seen, digests, outputs)
}

#[test]
fn copies_see_the_same_and_ticks_hash_the_same_at_1_2_4_and_8_workers() {
    let one = scenario(1);
    assert!(
        one.0.iter().any(|l| l.contains("region 003")),
        "the scenario makes regions"
    );
    assert!(one.0.iter().any(|l| l.contains("got [\"")), "and messages");
    for workers in [2, 4, 8] {
        let many = scenario(workers);
        assert_eq!(one.0, many.0, "what the copies saw, {workers} workers");
        assert_eq!(one.1, many.1, "tick digests, {workers} workers");
        assert_eq!(one.2, many.2, "tick outputs, {workers} workers");
    }
}

fn go(uuid: Uuid, at: [f64; 3]) -> Acted {
    let movement = Movement {
        position: Some(at),
        rotation: None,
        on_ground: false,
        horizontal_collision: false,
    };
    Acted::new(uuid, ClientAction::Move(movement)).unwrap()
}

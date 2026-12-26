//! A plugin flies and swims mobs (`test:flyer`): a bee goes along a flying path and
//! hovers, and a cod along a swimming one and stays, at the positions that the native code
//! gives for the same path. A cow ignores the flight.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::kernel::walker;
use orewyn::tools::testclient::Seen;
use orewyn::vanilla::physics::VanillaPhysics;
use orewyn_shared::ai::Walk;
use orewyn_shared::world::paths::FoundPath;
use orewyn_shared::world::physics::{BlockReader, Drive, Physics};

use crate::common;
use common::building::{joined, world};
use common::plugins;

/// The blocks of the flat world, stone up to 63, with the pool that the swim test fills.
struct Blocks {
    stone: u32,
    water: Option<u32>,
}

impl BlockReader for Blocks {
    fn block(&self, x: i32, y: i32, z: i32) -> Option<u32> {
        let pool = (3..=26).contains(&x) && (58..=62).contains(&y) && (-8..=8).contains(&z);
        match self.water {
            Some(water) if pool => Some(water),
            _ => (y <= 62).then_some(self.stone),
        }
    }
}

fn physics() -> VanillaPhysics {
    let report = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../data/vanilla/26.4.1/reports/collision.json"
    );
    let report = std::fs::read_to_string(report).unwrap();
    VanillaPhysics::from_report(&report, &common::flat::registry()).unwrap()
}

fn path(nodes: &str) -> Walk {
    let node = |n: &str| {
        let v: Vec<i32> = n.split(',').map(|v| v.parse().unwrap()).collect();
        [v[0], v[1], v[2]]
    };
    Walk::new(&FoundPath {
        nodes: nodes.split(' ').map(node).collect(),
        target: [0; 3],
        reached: true,
        distance: 0.0,
        climb_to: None,
    })
}

/// What the plugin told of one tick: where the bee is and faces, whether the path is
/// walked, and the height of the cow.
fn told(message: &str) -> Option<([f64; 3], f32, bool, f64)> {
    let mut words = message.strip_prefix("at ")?.split(' ');
    let mut next = || words.next().unwrap();
    let position = [(); 3].map(|()| next().parse().unwrap());
    let yaw = next().parse().unwrap();
    let done = next().parse().unwrap();
    Some((position, yaw, done, next().parse().unwrap()))
}

/// How a path moves a mob at a place.
type Step = fn(&mut Walk, [f64; 3]) -> Option<(f32, Drive)>;

/// What one command of the plugin does, and how the native code repeats it.
struct Case {
    command: &'static str,
    /// The pool that the command swims in, if it swims.
    pool: bool,
    kind: &'static str,
    start: [f64; 3],
    still: Drive,
    step: Step,
    end: [f64; 3],
}

async fn runs_as_native(case: Case) {
    let dir = plugins::package_of("orewyn_test_flyer");
    let extra = world("creative", 0.5, None).replace(
        "generator",
        "physics = \"vanilla:physics\"\nmobs = \"vanilla:mobs\"\ngenerator",
    );
    let config = plugins::config(&dir, &extra);
    let providers = common::building::providers("stone");
    let instance = Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .unwrap();
    let mut ann = joined(&instance, "Ann").await;
    if case.pool {
        instance.command("fill 3 58 -8 26 62 8 water");
    }
    ann.command(case.command).await.unwrap();

    let (mut said, mut arrived) = (Vec::new(), 0);
    while arrived < 40 {
        assert!(said.len() < 600, "the path was not finished: {said:?}");
        match ann.next_seen(Duration::from_secs(10)).await.unwrap() {
            Some(Seen::Message(m)) => {
                assert_ne!(m, "no path");
                if m.starts_with("at ") || m.starts_with("path ") {
                    arrived += usize::from(told(&m).is_some_and(|t| t.2));
                    said.push(m);
                }
            }
            Some(_) => {}
            None => panic!("it did not arrive: {said:?}"),
        }
    }

    let physics = physics();
    let registry = common::flat::registry();
    let state = |name| registry.state_id(name, &[]).unwrap();
    let blocks = Blocks {
        stone: state("minecraft:stone"),
        water: case.pool.then(|| {
            registry
                .state_id_or_default("minecraft:water", &[])
                .unwrap()
        }),
    };
    let mut body = walker(case.kind, case.start).unwrap();
    // A drive moves the mob in the tick after the one that sent it.
    let (mut walk, mut sent) = (None, (0.0, case.still));
    let mut first = true;
    for message in &said {
        if let Some(nodes) = message.strip_prefix("path ") {
            walk = Some(path(nodes));
            continue;
        }
        let Some((position, yaw, _, cow)) = told(message) else {
            continue;
        };
        // The animal may have lived a tick or more, still, before the plugin first saw it:
        // which tick runs first after the spawn is not fixed.
        for _ in 0..if std::mem::take(&mut first) { 5 } else { 0 } {
            if body.pos.map(f64::to_bits) != position.map(f64::to_bits) {
                physics.live(&blocks, &mut body, case.still);
            }
        }
        assert_eq!(
            body.pos.map(f64::to_bits),
            position.map(f64::to_bits),
            "{said:?}"
        );
        assert!((cow - 63.0).abs() < 1.0e-6, "the cow flew: {cow}");
        let step = walk.as_mut().and_then(|w| (case.step)(w, body.pos));
        body.yaw = sent.0;
        physics.live(&blocks, &mut body, sent.1);
        sent = step.unwrap_or((yaw, case.still));
    }
    let far: f64 = (0..3)
        .map(|i| (body.pos[i] - case.end[i]).abs())
        .fold(0.0, f64::max);
    assert!(far < 1.5, "{:?}", body.pos);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_flies_a_bee_along_a_path_as_the_native_code_does_and_it_hovers() {
    runs_as_native(Case {
        command: "fly 0 68 6",
        pool: false,
        kind: "bee",
        start: [6.5, 66.0, 0.5],
        still: Drive::HOVER,
        step: |walk, at| walk.fly(at, 0.7, 0.6),
        end: [0.5, 68.0, 6.5],
    })
    .await;
}

#[tokio::test]
async fn a_plugin_swims_a_cod_along_a_path_as_the_native_code_does_and_it_stays() {
    runs_as_native(Case {
        command: "swim 14 60 5",
        pool: true,
        kind: "cod",
        start: [6.5, 60.0, 0.5],
        still: Drive::AFLOAT,
        step: |walk, at| walk.swim(at, 0.5, 0.7),
        end: [14.5, 60.0, 5.5],
    })
    .await;
}

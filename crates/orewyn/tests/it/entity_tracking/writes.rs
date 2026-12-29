//! What one tick sends a client leaves the instance in one write (ADR-2909).

use crate::common;

use common::clients::only;
use common::worlds::{join, others_until};
use orewyn::kernel::EntityOp;
use orewyn::net::counters;
use orewyn::tools::testclient::Other;
use uuid::Uuid;

const WORLDS: &str = "keep-alive-interval-ms = 2000\nkeep-alive-timeout-ms = 8000\n\
    [worlds]\ndefault = \"orewyn:lobby\"\n\
    [worlds.\"orewyn:lobby\"]\nspawn = [0.5, 64.0, 0.5]\ngame-mode = \"adventure\"\n";
const MOVERS: u32 = 16;
const ROUNDS: u32 = 10;

#[tokio::test]
async fn the_moves_of_many_entities_reach_a_client_in_one_write_for_each_tick() {
    let instance = common::plugins::start(&only(""), WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let place = |number: u32, x: f64| (Uuid::from_u128(u128::from(number) + 1), [x, 64.0, 0.5]);
    for number in 0..MOVERS {
        let (uuid, position) = place(number, 2.5);
        instance.entity(EntityOp::Spawn {
            world: "orewyn:lobby".into(),
            uuid,
            kind: "block_display".into(),
            data: 0,
            position,
        });
    }
    let spawned = |got: &[Other]| {
        let of = got.iter().filter(|o| matches!(o, Other::Spawned { .. }));
        of.count() >= MOVERS as usize
    };
    others_until(&mut ann, spawned).await;

    let tick = || instance.kernel_stats().ticks();
    let (before, first) = (counters::snapshot().writes_out, tick());
    let mut moves = 0;
    for round in 1..=ROUNDS {
        for number in 0..MOVERS {
            let (uuid, position) = place(number, 2.5 + f64::from(round) * 0.25);
            instance.entity(EntityOp::Move {
                uuid,
                position,
                rotation: [0.0; 2],
                on_ground: false,
            });
        }
        let last = 2.5 + f64::from(round) * 0.25;
        let arrived = |got: &[Other]| {
            let at = |o: &&Other| matches!(o, Other::Moved { position, .. } if position.0.to_bits() == last.to_bits());
            got.iter().filter(at).count() >= MOVERS as usize
        };
        let got = others_until(&mut ann, arrived).await;
        moves += got.len();
    }
    let writes = counters::snapshot().writes_out - before;
    let ticks = tick() - first;
    assert!(moves >= (MOVERS * ROUNDS) as usize, "{moves} moves");
    // Besides the moves, the client gets the time and a keep-alive now and then.
    assert!(writes <= ticks + 2, "{writes} writes in {ticks} ticks");
    instance.shutdown().await;
}

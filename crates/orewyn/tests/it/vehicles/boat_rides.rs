//! A client repeats the rides that a vanilla client rowed, recorded in
//! `tests/movement/boats`, and the instance takes every move (issue #1569).

use orewyn::instance::{Instance, WorldProviders};
use orewyn::tools::testclient::protocol::generated::play::serverbound::MoveVehicle;
use orewyn::tools::testclient::protocol::generated::types::{
    InteractionHand, PositionAndRotation, Vec3d,
};
use orewyn::tools::testclient::{Other, Seen, TestClient};

use super::boats::riders;
use crate::common;
use crate::common::building::{HOTBAR, item};
use crate::common::clients::only;
use crate::common::clock::count_ticks;
use crate::common::movement::PATIENCE;
use crate::common::traces::{Course, Steering, Tick, Trace};
use crate::common::worlds::{join, next_seen, others_until, seen};
use crate::minecarts::{others, spawned};

/// An instance with the world of a ride, and Ann in a boat at its start.
async fn seated(trace: &Trace) -> (Instance, TestClient, i32) {
    let providers = WorldProviders::default().generator("test:course", Course::of(trace));
    let extra = format!(
        "keep-alive-interval-ms = 100\nkeep-alive-timeout-ms = 4000\n\
         [worlds]\ndefault = \"orewyn:course\"\nview-distance = 6\n\
         [worlds.\"orewyn:course\"]\ngenerator = \"test:course\"\nphysics = \"vanilla:physics\"\n\
         spawn = {:?}\ngame-mode = \"creative\"\n",
        trace.start
    );
    let dir = only("");
    let config = common::plugins::config(&dir, &extra);
    let instance = Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .inspect(count_ticks)
        .unwrap();
    let (mut ann, _) = join(&instance, "Ann").await;
    assert!(ann.wait_for_chunks(81, PATIENCE).await.unwrap());
    seen(&mut ann, 300).await;
    // Straight down, the boat goes where Ann stands.
    ann.set_creative_slot(HOTBAR, item("oak_boat"))
        .await
        .unwrap();
    ann.use_item(InteractionHand::MainHand, (-90.0, 90.0), 1)
        .await
        .unwrap();
    let got = others_until(&mut ann, |got| !spawned(got).is_empty()).await;
    let boat = spawned(&got)[0].0;
    ann.use_entity(boat, InteractionHand::MainHand)
        .await
        .unwrap();
    others_until(&mut ann, |got| riders(got, boat).is_some()).await;
    (instance, ann, boat)
}

/// Sends a tick of a ride as the client of the rower does, and gives what it saw.
async fn row(client: &mut TestClient, tick: &Tick, steering: &Steering) -> Vec<Other> {
    let keys = steering.keys;
    client
        .paddle(
            keys.forward || (keys.right && !keys.left),
            keys.forward || (keys.left && !keys.right),
        )
        .await
        .unwrap();
    let ([x, y, z], [y_rot, x_rot]) = (tick.pos, tick.rot);
    let moving_to = PositionAndRotation {
        position: Vec3d { x, y, z },
        y_rot,
        x_rot,
    };
    let sent = MoveVehicle {
        moving_to,
        on_ground: tick.ground,
    };
    client.send_packet(&sent).await.unwrap();
    others(client, 25).await
}

/// Rows a recorded ride and checks that no move of it is put back.
async fn ride(name: &str) {
    let trace = Trace::read(name);
    let (instance, mut ann, _) = seated(&trace).await;
    let mut got = Vec::new();
    for (tick, steering) in trace.moves.iter().zip(&trace.steering) {
        got.extend(row(&mut ann, tick, steering).await);
    }
    got.extend(others(&mut ann, 500).await);
    let back: Vec<&Other> = got
        .iter()
        .filter(|o| matches!(o, Other::VehicleMoved(_)))
        .collect();
    assert!(back.is_empty(), "{name}: {back:?}");
    // Getting out shows where the instance has the boat: at the end of the ride.
    let end = trace.moves.last().unwrap().pos;
    ann.sneak(true).await.unwrap();
    let off = loop {
        if let Seen::Teleport { position, .. } = next_seen(&mut ann).await {
            break position;
        }
    };
    assert!(
        (off.0 - end[0]).hypot(off.2 - end[2]) < 3.0,
        "{name}: {off:?} is far from {end:?}"
    );
    instance.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_recorded_ride_on_water_is_not_put_back() {
    ride("boats/water").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_recorded_ride_on_land_is_not_put_back() {
    ride("boats/land").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_recorded_ride_on_ice_is_not_put_back() {
    ride("boats/ice").await;
}

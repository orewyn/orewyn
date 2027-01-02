//! `turn`, `look_at` and `look_at_entity` of `host:clients/manage`: a player who moves is
//! turned where it is (issue #3733).

use orewyn::instance::Instance;
use orewyn::tools::testclient::TestClient;
use orewyn::tools::testclient::protocol::generated::play::Clientbound;
use orewyn::tools::testclient::protocol::generated::types::EntityAnchor;

use crate::common::building::registry_id;
use crate::common::clients::only;
use crate::common::clock::{self, hurry};
use crate::common::movement::PATIENCE;
use crate::common::scene;
use crate::common::worlds::{join, seen_until};
use crate::plugins::changes::standing;

/// What a client is sent until the instance has answered twice. An answer need not wait for
/// a tick (ADR-0683), so this does not say that a command before it has run.
async fn packets(client: &mut TestClient) -> Vec<Clientbound> {
    let mut got = Vec::new();
    for _ in 0..2 {
        client.request_statistics().await.unwrap();
        loop {
            let packet = client.recv_play().await.unwrap();
            let answer = matches!(packet, Clientbound::AwardStats(_));
            got.push(packet);
            if answer {
                break;
            }
        }
    }
    got
}

/// Runs the command and returns the one turn that `ann` is sent. Nothing moves her: no
/// setback, no velocity and no message of `test:changes-see`, which hears each teleport.
async fn turned(instance: &Instance, ann: &mut TestClient, command: &str) -> Clientbound {
    instance.command(command);
    let mut turns = Vec::new();
    // A time, not a number of answers: these can all come before the plugin has run.
    let deadline = clock::now() + PATIENCE;
    while turns.is_empty() {
        assert!(clock::now() < deadline, "{command}: no turn");
        for packet in packets(ann).await {
            match packet {
                Clientbound::PlayerRotation(_) | Clientbound::PlayerLookAt(_) => {
                    turns.push(packet);
                }
                Clientbound::PlayerPosition(_)
                | Clientbound::SetEntityMotion(_)
                | Clientbound::SystemChat(_) => panic!("{command}: {packet:?}"),
                _ => {}
            }
        }
    }
    assert_eq!(turns.len(), 1, "{command}: {turns:?}");
    turns.remove(0)
}

/// Waits until `bob` sees the other player at `z`, looking along `(yaw, pitch)`.
async fn sees(bob: &mut TestClient, z: f64, [yaw, pitch]: [f32; 2]) {
    let player = registry_id("entity_type", "player");
    let near = |a: f32, b: f32| (a - b).rem_euclid(360.0).min((b - a).rem_euclid(360.0)) < 2.0;
    seen_until(bob, |bob, _| {
        bob.entities().any(|e| {
            e.kind == player
                && (e.position.2 - z).abs() < 0.01
                && near(e.yaw, yaw)
                && near(e.pitch, pitch)
        })
    })
    .await;
}

#[tokio::test]
async fn a_plugin_turns_a_moving_player_where_it_is() {
    hurry();
    let dir = scene::add(only("test:changes-see"));
    let (instance, mut ann, _) = standing(&dir, "creative", |_| true).await;
    let (mut bob, bob_joined) = join(&instance, "Bob").await;
    ann.look(30.0, 0.0).await.unwrap();
    ann.move_to(0.5, 63.0, 0.7).await.unwrap();
    sees(&mut bob, 0.7, [30.0, 0.0]).await;
    packets(&mut ann).await;

    let packet = turned(&instance, &mut ann, "scene turn Ann ~60 10").await;
    let Clientbound::PlayerRotation(r) = packet else {
        panic!("{packet:?}");
    };
    assert_eq!((r.y_rot, r.relative_y), (60.0, true));
    assert_eq!((r.x_rot, r.relative_x), (10.0, false));
    // The instance keeps the new view before the client says it, and the position stays.
    sees(&mut bob, 0.7, [90.0, 10.0]).await;

    // The client answers with its view and walks on: no setback.
    ann.look(90.0, 10.0).await.unwrap();
    ann.move_to(0.5, 63.0, 0.9).await.unwrap();
    sees(&mut bob, 0.9, [90.0, 10.0]).await;

    // Towards +x from the eyes, at their height.
    let packet = turned(&instance, &mut ann, "scene face Ann eyes 10.5 64.62 0.9").await;
    let Clientbound::PlayerLookAt(l) = packet else {
        panic!("{packet:?}");
    };
    assert_eq!(l.from_anchor, EntityAnchor::Eyes);
    assert_eq!((l.x, l.y, l.z), (10.5, 64.62, 0.9));
    assert!(l.entity.is_none(), "{:?}", l.entity);
    sees(&mut bob, 0.9, [270.0, 0.0]).await;

    let command = "scene face-entity Ann eyes Bob feet";
    let packet = turned(&instance, &mut ann, command).await;
    let Clientbound::PlayerLookAt(l) = packet else {
        panic!("{packet:?}");
    };
    let entity = l.entity.expect("an entity");
    assert_eq!(entity.entity_id.0, bob_joined.entity_id);
    assert_eq!(entity.anchor, EntityAnchor::Feet);

    ann.move_to(0.5, 63.0, 1.1).await.unwrap();
    assert!(
        !packets(&mut ann)
            .await
            .iter()
            .any(|p| matches!(p, Clientbound::PlayerPosition(_)))
    );
    instance.shutdown().await;
}

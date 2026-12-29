//! The buttons of a test instance block, and the waits for what they cause.

use orewyn::tools::testclient::protocol::generated::types::{
    Rotation, TestInstanceAction, TestInstanceData, TestInstanceStatus, Vec3i,
};
use orewyn::tools::testclient::protocol::{Identifier, VarInt};
use orewyn::tools::testclient::{Seen, TestClient};

use super::AT;
use crate::common::answers::{answered, seen_until};
use crate::common::worlds::message;

/// Presses a button of the block at [`AT`], with `test` and `size` on its screen.
pub(crate) async fn send(
    client: &mut TestClient,
    action: TestInstanceAction,
    test: &str,
    size: [i32; 3],
) {
    let [x, y, z] = size.map(VarInt);
    let data = TestInstanceData {
        test: Some(Identifier::new(test).unwrap()),
        size: Vec3i { x, y, z },
        rotation: Rotation::None,
        ignore_entities: false,
        status: TestInstanceStatus::Cleared,
        error_message: None,
    };
    client.test_instance_action(AT, action, data).await.unwrap();
}

/// What the client sees until something that is the `last` to be expected, and what had
/// come by the time its next command is answered.
pub(crate) async fn through(client: &mut TestClient, last: impl Fn(&Seen) -> bool) -> Vec<Seen> {
    let mut got = seen_until(client, |got| got.iter().any(&last)).await;
    got.extend(rest(client).await);
    got
}

/// What the client has been sent and not read: all up to the refusal of a command.
pub(crate) async fn rest(client: &mut TestClient) -> Vec<Seen> {
    let mut got = answered(client, "end-of-press").await;
    let refusal = message("Unknown or incomplete command: end-of-press");
    got.retain(|s| *s != refusal);
    got
}

//! Of two players who reach one item, the one with the lower UUID takes it.

use crate::common::building::{dig, joined, world};
use crate::common::inventory::Player;
use crate::common::scene::{self, start};
use orewyn::net::auth::offline_uuid;
use orewyn::tools::testclient::protocol::generated::types::PlayerActionKind;

use super::{item, until_merged};

#[tokio::test]
async fn of_two_players_in_reach_the_one_with_the_lower_uuid_takes_an_item() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    // Not the order in which they join, so that only the UUIDs can decide.
    let mut names = ["Ann", "Bob"];
    names.sort_by_key(|name| std::cmp::Reverse(offline_uuid(name)));
    let [higher, lower] = names;
    let mut higher_client = joined(&instance, higher).await;
    let mut lower_client = Player::new(joined(&instance, lower).await);
    higher_client.move_to(0.5, 63.0, 0.5).await.unwrap();
    scene::give(&instance, higher, "diamond", 5);
    crate::common::answers::seen_until(&mut higher_client, |got| super::carried(got) == Some(5))
        .await;
    dig(
        &mut higher_client,
        PlayerActionKind::DropAllItems,
        [0, 0, 0],
        0,
    )
    .await;
    until_merged(&mut higher_client, 5).await;
    // Both stand where it lies, in the same place.
    higher_client.move_to(0.5, 63.0, 3.0).await.unwrap();
    lower_client.client.move_to(0.5, 63.0, 3.0).await.unwrap();
    lower_client
        .until(|p| p.own.total(item("diamond")) == 5)
        .await;
    instance.shutdown().await;
}

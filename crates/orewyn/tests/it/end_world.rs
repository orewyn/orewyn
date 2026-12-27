//! An End world (milestone 0.1.2): the dimension type that the client gets and its chunks.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use crate::common;

mod gateways;

use common::dimensions::{chunks, start};
use common::worlds::join;

#[tokio::test]
async fn a_client_in_an_end_world_gets_its_dimension_type() {
    let worlds = "[worlds.\"orewyn:end\"]\ntype = \"minecraft:the_end\"\ngenerator = \"test:flat\"\nspawn = [0.5, 128.0, 0.5]\n";
    let instance = start(worlds).await.expect("instance starts");
    let (mut client, joined) = join(&instance, "Ann").await;
    assert_eq!(joined.dimension, "orewyn:end");
    chunks(&mut client).await;
    assert_eq!(client.dimension_type(), "minecraft:the_end");
    let reg = common::flat::registry();
    let id = |n: &str| reg.state_id(n, &[]);
    assert_eq!(client.block_at(5, 0, 5), id("minecraft:bedrock"));
    assert_eq!(client.block_at(5, -1, 5), None, "nothing below y 0");
    assert_eq!(client.block_at(5, 256, 5), None, "256 blocks high");
    instance.shutdown().await;
}

//! A stream of water carries primed TNT and leaves a falling block where it is, as vanilla
//! 26.4.1: only TNT looks for currents.

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Other, TestClient};

use crate::common::building::{joined, passes, world};
use crate::common::mobs::removed;
use crate::common::scene;
use crate::common::worlds::{entity_kind, others_until};

/// A player beside water that runs from x = 0 towards +x between two walls, three blocks
/// wide, so that primed TNT, which hops as it is lit, comes down between them.
async fn stream() -> (Instance, TestClient) {
    let instance = scene::start(&world("creative", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    scene::fill(&instance, [-1, 63, -2], [9, 63, 2], "glass");
    scene::fill(&instance, [0, 63, -1], [8, 63, 1], "air");
    scene::fill(&instance, [0, 63, -1], [0, 63, 1], "water");
    // Seven blocks on, at five ticks each.
    passes(&mut ann, [7, 63, 0], "water[level=7]").await;
    (instance, ann)
}

#[tokio::test]
async fn a_stream_carries_primed_tnt() {
    let (instance, mut ann) = stream().await;
    scene::block(&instance, [2, 66, -1], "redstone_block");
    scene::block(&instance, [2, 66, 0], "tnt");
    // Until it explodes, however long the ticks take.
    let tnt = entity_kind("tnt");
    let lit = |got: &[Other]| {
        got.iter().find_map(|o| match o {
            Other::Spawned { id, kind, .. } if *kind == tnt => Some(*id),
            _ => None,
        })
    };
    let got = others_until(&mut ann, |got| lit(got).is_some_and(|id| removed(got, id))).await;
    let id = lit(&got);
    let last = got.iter().rev().find_map(|o| match o {
        Other::Moved {
            id: moved,
            position,
            ..
        } if Some(*moved) == id => Some(*position),
        _ => None,
    });
    // Without the stream its hop of 0.02 blocks a tick leaves it short of x = 3. With it, it
    // goes on by 0.045 a tick once it is in, as in vanilla. The last move that a client hears
    // of may be some ticks before the end.
    let (x, _, z) = last.expect("the TNT moved");
    assert!(x > 4.0 && (z - 0.5).abs() < 1.0, "{x} {z}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_stream_does_not_carry_a_falling_block() {
    let (instance, mut ann) = stream().await;
    scene::block(&instance, [4, 68, 0], "sand");
    passes(&mut ann, [4, 63, 0], "sand").await;
    instance.shutdown().await;
}

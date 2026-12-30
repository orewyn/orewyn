//! Sleeping in beds, as a client sees it (issue #257).

use crate::common;
use crate::statistics::Screen;
use common::beds::{HEAD, SLEEPING, bed, poses, said, stand, teleported};
use common::building::{joined, start, state, state_of, world};
use common::worlds::{nothing_for, others_until, seen_until};
use orewyn::tools::testclient::protocol::generated::types::BlockFace;
use orewyn::tools::testclient::{Other, Seen, TestClient};

/// Waits until the client sees the head of the bed of `kind`, and the night if `night`.
async fn laid(client: &mut TestClient, kind: &str, night: bool) {
    let head = state_of(&format!("{kind}[facing=east,part=head]"));
    let dark = |c: &TestClient| c.time().is_some_and(|t| t.1 % 24_000 >= 13_000);
    seen_until(client, |c, _| {
        c.block_at(HEAD[0], HEAD[1], HEAD[2]) == head && (!night || dark(c))
    })
    .await;
}

/// Some message tells of the players who sleep.
fn of_sleep(got: &[Seen]) -> bool {
    let line =
        |s: &Seen| matches!(s, Seen::Message(t) | Seen::ActionBar(t) if t.starts_with("sleep."));
    got.iter().any(line)
}

#[tokio::test]
async fn a_player_sleeps_through_the_night_and_wakes_in_the_morning() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = stand(&instance, "Ann", 0.5).await;
    bed(&instance, "red_bed");
    instance.command("time set night");
    laid(&mut ann, "red_bed", true).await;

    ann.use_item_on([1, 63, 0], BlockFace::Up, 1).await.unwrap();
    let got = seen_until(&mut ann, |_, got| {
        said(got, "block.minecraft.set_spawn") && said(got, "sleep.skipping_night")
    })
    .await;
    assert!(said(&got, "block.minecraft.set_spawn"), "{got:?}");
    assert!(said(&got, "sleep.skipping_night"), "{got:?}");

    // Deep sleep takes 100 ticks, then it is morning and Ann stands beside the bed.
    let got = seen_until(&mut ann, |c, got| {
        let up = teleported(got).is_some_and(|at| (at.1 - 63.0).abs() < 0.01);
        up && c.time().is_some_and(|t| t.1 >= 24_000)
    })
    .await;
    let at = teleported(&got).unwrap_or_else(|| panic!("Ann did not get up: {got:?}"));
    assert!((at.1 - 63.0).abs() < 0.01, "{at:?}");
    let day = ann.time().unwrap().1;
    assert!((24_000..24_200).contains(&day), "{day}");
    let screen = Screen::ask(&mut ann).await;
    assert_eq!(screen.custom("sleep_in_bed"), Some(1));
    instance.shutdown().await;
}

#[tokio::test]
async fn half_the_players_are_counted_and_one_may_get_up_again() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = stand(&instance, "Ann", 0.5).await;
    bed(&instance, "red_bed");
    let mut bob = stand(&instance, "Bob", 1.5).await;
    instance.command("time set night");
    laid(&mut ann, "red_bed", true).await;
    laid(&mut bob, "red_bed", true).await;

    ann.use_item_on(HEAD, BlockFace::Up, 1).await.unwrap();
    let counted = "sleep.players_sleeping(1,2)";
    let got = seen_until(&mut ann, |_, got| said(got, counted)).await;
    assert!(said(&got, counted), "{got:?}");
    let others = others_until(&mut bob, |o| poses(o).contains(&SLEEPING)).await;
    assert!(poses(&others).contains(&SLEEPING), "{others:?}");

    bob.use_item_on(HEAD, BlockFace::Up, 1).await.unwrap();
    let occupied = "block.minecraft.bed.occupied";
    let got = seen_until(&mut bob, |_, got| said(got, occupied)).await;
    assert!(said(&got, "block.minecraft.bed.occupied"), "{got:?}");

    ann.leave_bed().await.unwrap();
    let got = seen_until(&mut ann, |_, got| {
        teleported(got).is_some() && said(got, "sleep.players_sleeping(0,2)")
    })
    .await;
    assert!(teleported(&got).is_some(), "{got:?}");
    assert!(said(&got, "sleep.players_sleeping(0,2)"), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_bed_refuses_by_day_and_from_too_far_but_keeps_the_spawn_point() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = stand(&instance, "Ann", 0.5).await;
    bed(&instance, "red_bed");
    laid(&mut ann, "red_bed", false).await;
    ann.use_item_on(HEAD, BlockFace::Up, 1).await.unwrap();
    let got = seen_until(&mut ann, |_, got| {
        said(got, "block.minecraft.set_spawn") && said(got, "block.minecraft.bed.no_sleep")
    })
    .await;
    assert!(said(&got, "block.minecraft.set_spawn"), "{got:?}");
    assert!(said(&got, "block.minecraft.bed.no_sleep"), "{got:?}");

    ann.move_to(-3.5, 63.0, 0.5).await.unwrap();
    ann.use_item_on(HEAD, BlockFace::Up, 2).await.unwrap();
    let far = "block.minecraft.bed.too_far_away";
    let got = seen_until(&mut ann, |_, got| said(got, far)).await;
    assert!(said(&got, "block.minecraft.bed.too_far_away"), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_straw_bed_sets_no_spawn_point_and_falls_apart_after_use() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = stand(&instance, "Ann", 0.5).await;
    bed(&instance, "straw_bed");
    instance.command("time set night");
    laid(&mut ann, "straw_bed", true).await;
    ann.use_item_on(HEAD, BlockFace::Up, 1).await.unwrap();
    let got = seen_until(&mut ann, |_, got| of_sleep(got)).await;
    assert!(!said(&got, "block.minecraft.set_spawn"), "{got:?}");
    let spawn = |s: &Seen| matches!(s, Seen::Message(t) | Seen::ActionBar(t) if t == "block.minecraft.set_spawn");
    nothing_for(&mut ann, 500, spawn).await;
    ann.leave_bed().await.unwrap();
    let air = state("air");
    seen_until(&mut ann, |c, _| {
        c.block_at(2, 63, 0) == air && c.block_at(1, 63, 0) == air
    })
    .await;
    assert_eq!(ann.block_at(2, 63, 0), air);
    assert_eq!(ann.block_at(1, 63, 0), air);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_sleeper_who_leaves_comes_back_beside_the_bed() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world");
    let instance = start(&world("survival", 0.5, Some(&path)), "stone").await;
    let mut bob = stand(&instance, "Bob", 1.5).await;
    let mut ann = stand(&instance, "Ann", 0.5).await;
    bed(&instance, "red_bed");
    instance.command("time set night");
    laid(&mut ann, "red_bed", true).await;
    ann.use_item_on(HEAD, BlockFace::Up, 1).await.unwrap();
    seen_until(&mut ann, |_, got| of_sleep(got)).await;
    drop(ann);
    let gone = |got: &[Other]| got.iter().any(|o| matches!(o, Other::Removed(_)));
    others_until(&mut bob, gone).await;

    let _ann = joined(&instance, "Ann").await;
    let came = |got: &[Other]| got.iter().any(|o| matches!(o, Other::Spawned { .. }));
    let got = others_until(&mut bob, came).await;
    let at = got.iter().find_map(|o| match o {
        Other::Spawned { position, .. } => Some(*position),
        _ => None,
    });
    let at = at.unwrap_or_else(|| panic!("Ann did not come back: {got:?}"));
    // Beside the bed, on the floor, not in it.
    assert!((at.1 - 63.0).abs() < 0.01, "{at:?}");
    assert!(at.2.abs() > 0.9 || at.0 < 1.0 || at.0 > 3.0, "{at:?}");
    instance.shutdown().await;
}

//! Mobs and players push each other apart, and too many in one block are hurt.

use crate::common::clock::{InGame, hurry};
use std::time::Duration;

use orewyn::tools::testclient::Other;

use super::{config, next, spawned};
use crate::common;
use common::building::{joined, start};

/// Where `id` was last seen, if it moved.
fn x_of(seen: &[Other], id: i32) -> Option<f64> {
    seen.iter().rev().find_map(|o| match o {
        Other::Moved {
            id: moved,
            position,
            ..
        } if *moved == id => Some(position.0),
        _ => None,
    })
}

/// Two llamas, which walk and have no mind, so only a push moves them, 0.1 apart in the
/// block at 4 63 4 after `commands`. Returns how far apart they end.
async fn llamas_after(commands: &[&str]) -> f64 {
    let instance = start(&config(None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    for command in commands {
        instance.command(command);
    }
    instance.command("summon llama 4.45 63 4.5");
    instance.command("summon llama 4.55 63 4.5");
    let mut seen = next(&mut ann, |s| spawned(s, "llama").len() == 2).await;
    let llamas = spawned(&seen, "llama");
    seen.extend(ann.others_in(Duration::from_secs(2)).await.unwrap());
    instance.shutdown().await;
    x_of(&seen, llamas[1]).unwrap_or(4.55) - x_of(&seen, llamas[0]).unwrap_or(4.45)
}

#[tokio::test]
async fn two_animals_in_one_block_move_apart() {
    hurry();
    let apart = llamas_after(&[]).await;
    assert!(apart > 0.5, "{apart}");
}

#[tokio::test]
async fn animals_on_a_ladder_do_not_push_each_other() {
    let ladder = [
        "setblock 4 63 5 stone",
        "setblock 4 63 4 ladder[facing=north]",
    ];
    let apart = llamas_after(&ladder).await;
    assert!(apart < 0.2, "{apart}");
}

#[tokio::test]
async fn a_player_pushes_the_animal_beside_it_away() {
    hurry();
    let instance = start(&config(None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    // She stands at x 0.5.
    instance.command("summon llama 0.8 63 0.5");
    let mut seen = next(&mut ann, |s| !spawned(s, "llama").is_empty()).await;
    let llama = spawned(&seen, "llama")[0];
    seen.extend(ann.others_in(Duration::from_secs(2)).await.unwrap());
    assert!(x_of(&seen, llama).unwrap() > 1.0, "{seen:#?}");
    instance.shutdown().await;
}

/// Cows in a hole of one block, and what Ann sees of them for two seconds.
async fn cows_in_a_hole(count: usize, commands: &[&str]) -> (Vec<i32>, Vec<Other>) {
    let instance = start(&config(None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("fill 3 63 3 5 64 5 glass");
    instance.command("fill 4 63 4 4 64 4 air");
    for command in commands {
        instance.command(command);
    }
    for _ in 0..count {
        instance.command("summon cow 4.5 63 4.5");
    }
    let mut seen = next(&mut ann, |s| spawned(s, "cow").len() == count).await;
    seen.extend(ann.others_in(Duration::from_secs(2)).await.unwrap());
    instance.shutdown().await;
    (spawned(&seen, "cow"), seen)
}

fn hurt(cows: &[i32], seen: &[Other]) -> bool {
    cows.iter().any(|&cow| seen.contains(&Other::Damaged(cow)))
}

/// The default of 24 counts the others, so it takes 25, as in vanilla.
#[tokio::test]
async fn twenty_five_cows_in_a_hole_are_crammed() {
    hurry();
    let (cows, seen) = cows_in_a_hole(25, &[]).await;
    assert!(hurt(&cows, &seen), "{seen:#?}");
}

#[tokio::test]
async fn the_game_rule_sets_how_many_cram() {
    hurry();
    let (cows, seen) = cows_in_a_hole(3, &["gamerule max_entity_cramming 2"]).await;
    assert!(hurt(&cows, &seen), "{seen:#?}");
    let (cows, seen) = cows_in_a_hole(3, &["gamerule max_entity_cramming 0"]).await;
    assert!(!hurt(&cows, &seen), "{seen:#?}");
}

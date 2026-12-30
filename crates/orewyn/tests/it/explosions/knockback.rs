//! The push of an explosion, which Blast Protection shortens (issue #2862).

use crate::common::barriers::command_seen;
use crate::common::barriers::fights_until;
use crate::common::building::handled;
use crate::common::building::{joined, start, world};
use crate::common::worlds::others_until;
use orewyn::tools::testclient::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Fought, Other};

/// How fast the push of the first explosion in `got` is across the ground.
fn push_of(got: &[Fought], who: Option<i32>) -> Option<f64> {
    let mut after = got.iter().skip_while(|f| **f != Fought::Exploded);
    let (x, _, z) = after.find_map(|f| match *f {
        Fought::Impulse { velocity, .. } if who.is_none() => Some(velocity),
        Fought::Velocity { id, velocity } if who == Some(id) => Some(velocity),
        _ => None,
    })?;
    Some(x.hypot(z))
}

fn pushed(got: &[Fought], who: Option<i32>) -> f64 {
    push_of(got, who).unwrap_or_else(|| panic!("no push: {got:?}"))
}

/// The zombie that appeared east or west of the TNT.
fn zombie(got: &[Other], east: bool) -> Option<i32> {
    got.iter().find_map(|o| match *o {
        Other::Spawned { id, position, .. } if (position.0 > 0.5) == east => Some(id),
        _ => None,
    })
}

#[tokio::test]
async fn blast_protection_shortens_the_push_of_a_player() {
    let instance = start(&world("survival", 0.5, None), "dirt").await;
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    let give = "give Ann diamond_chestplate[enchantments={blast_protection:4}]";
    command_seen(&instance, &mut ann, give).await;
    // A right click puts the chestplate on.
    ann.use_item(InteractionHand::MainHand, (0.0, 0.0), 1)
        .await
        .unwrap();
    handled(&mut ann).await;
    instance.command("setblock 0 63 6 tnt");
    instance.command("setblock 1 63 6 redstone_block");
    let done = |got: &[Fought]| push_of(got, None).is_some();
    let (armored, bare) = tokio::join!(fights_until(&mut ann, done), fights_until(&mut bob, done));
    let (armored, bare) = (pushed(&armored, None), pushed(&bare, None));
    // Level IV takes 4 times 0.15 of the push.
    assert!((armored / bare - 0.4).abs() < 0.01, "{armored} {bare}");
    instance.shutdown().await;
}

#[tokio::test]
async fn blast_protection_shortens_the_push_of_a_mob() {
    let instance = start(&world("creative", 0.5, None), "dirt").await;
    let mut ann = joined(&instance, "Ann").await;
    // The TNT's fuse is 80 ticks; the zombies come late, so that they do not walk far.
    let stats = instance.kernel_stats();
    let late = stats.ticks() + 66;
    instance.command("setblock 0 63 8 tnt");
    instance.command("setblock 0 62 8 redstone_block");
    others_until(&mut ann, |_| stats.ticks() >= late).await;
    let armor = "equipment:{chest:{id:\"diamond_chestplate\",components:{\"minecraft:enchantments\":{\"minecraft:blast_protection\":4}}}}";
    instance.command(&format!("summon zombie -5.5 63 8.5 {{IsBaby:0b,{armor}}}"));
    instance.command("summon zombie 6.5 63 8.5 {IsBaby:0b}");
    let seen = others_until(&mut ann, |got| {
        zombie(got, false).is_some() && zombie(got, true).is_some()
    })
    .await;
    let (armored, bare) = (zombie(&seen, false).unwrap(), zombie(&seen, true).unwrap());
    let got = fights_until(&mut ann, |got| {
        push_of(got, Some(armored)).is_some() && push_of(got, Some(bare)).is_some()
    })
    .await;
    let (armored, bare) = (pushed(&got, Some(armored)), pushed(&got, Some(bare)));
    // Walking adds a little to the 0.4 that is left of the push.
    assert!(armored < bare * 0.7, "{armored} {bare}: {got:?}");
    instance.shutdown().await;
}

//! A player drinks an ominous bottle (issue #3144).

use orewyn::protocol::VarInt;
use orewyn::protocol::generated::types::DataComponent;
use orewyn::tools::testclient::{Effected, Seen};

use super::drink;
use crate::common::building::{HOTBAR, joined, registry_id, start, world};
use crate::common::fights::effects_until;
use crate::common::inventory::{Player, some};
use crate::common::setups::{fill_in_survival, told};

/// Drinks a bottle with `components`, and returns the level, the ticks and the flags of the bad
/// omen that it gives, once the bottle is gone.
async fn drunk(components: Vec<DataComponent>) -> (i32, i32, i8) {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    fill_in_survival(&instance, &mut ann, HOTBAR, "ominous_bottle", components).await;
    drink(&mut ann, 1).await;
    let omen = registry_id("mob_effect", "bad_omen");
    let find = |got: &[Effected]| {
        got.iter().find_map(|e| match *e {
            Effected::Started {
                effect,
                amplifier,
                duration,
                flags,
            } if effect == omen => Some((amplifier, duration, flags)),
            _ => None,
        })
    };
    let got = effects_until(&mut ann, |got| find(got).is_some()).await;
    let omen = find(&got).unwrap_or_else(|| panic!("no bad omen: {got:?}"));
    let mut ann = Player::new(ann);
    let slot = usize::try_from(HOTBAR).unwrap();
    // The next item goes into the slot only if the bottle left it, and shows the window.
    instance.command("give Ann dirt");
    let dirt = some("dirt", 1);
    ann.until(|a| a.own.at(slot) == dirt).await;
    // Those around hear the bottle break.
    let broke = "minecraft:item.ominous_bottle.dispose";
    told(
        &mut bob,
        |s| matches!(s, Seen::PlayedSound { name, .. } if name == broke),
    )
    .await;
    instance.shutdown().await;
    omen
}

#[tokio::test]
async fn an_ominous_bottle_gives_bad_omen_at_its_level() {
    let level = DataComponent::OminousBottleAmplifier { value: VarInt(3) };
    // Only the icon shows, with no particles.
    assert_eq!(drunk(vec![level]).await, (3, 120_000, 4));
}

#[tokio::test]
async fn an_ominous_bottle_without_a_level_gives_the_first() {
    assert_eq!(drunk(Vec::new()).await, (0, 120_000, 4));
}

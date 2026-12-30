//! A suspicious stew gives the effects that it holds (issue #3143).

use crate::common;
use crate::common::fights::effects_until;
use common::building::{HOTBAR, joined, registry_id, start, world};
use common::setups::fill_in_survival;
use orewyn::protocol::generated::types::{DataComponent, InteractionHand, StewEffect};
use orewyn::protocol::{PrefixedVec, VarInt};
use orewyn::tools::testclient::Effected;

#[tokio::test]
async fn an_eaten_suspicious_stew_gives_its_effects() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let speed = registry_id("mob_effect", "speed");
    let stew = DataComponent::SuspiciousStewEffects {
        value: PrefixedVec::new(vec![StewEffect {
            effect: VarInt(speed),
            duration: VarInt(200),
        }])
        .unwrap(),
    };
    fill_in_survival(&instance, &mut ann, HOTBAR, "suspicious_stew", vec![stew]).await;
    ann.use_item(InteractionHand::MainHand, (0.0, 0.0), 1)
        .await
        .unwrap();

    let started = |g: &[Effected]| {
        g.iter().find_map(|e| match *e {
            Effected::Started {
                effect,
                amplifier,
                duration,
                ..
            } if effect == speed => Some((amplifier, duration)),
            _ => None,
        })
    };
    let got = effects_until(&mut ann, |g| started(g).is_some()).await;

    assert_eq!(started(&got), Some((0, 200)), "{got:?}");
    instance.shutdown().await;
}

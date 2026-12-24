//! Every vanilla criterion can be earned through `Progress::handle`, apart from
//! those with a part on the committed list and the `impossible` trigger.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test"
)]

use crate::vanilla::progress::common;
use crate::vanilla::progress::witness;

use orewyn::vanilla::progress::predicate::NoExternal;
use orewyn::vanilla::progress::{Progress, Trigger, TriggerEvent};

#[test]
fn every_criterion_can_be_earned() {
    let Some(catalogue) = common::vanilla() else {
        return;
    };
    let fresh = Progress::new(&catalogue);
    let (mut earned, mut blocked) = (0, Vec::new());
    for i in catalogue.indices() {
        let adv = catalogue.advancement(i).unwrap();
        for c in adv.criteria() {
            let criterion = catalogue.criterion(c).unwrap();
            if criterion.trigger == Trigger::Impossible {
                continue;
            }
            let Some(facts) = witness::satisfy(&criterion.conditions) else {
                blocked.push(format!("{} {}", adv.id, criterion.name));
                continue;
            };
            let event = TriggerEvent {
                trigger: criterion.trigger,
                facts,
            };
            let outcome = fresh
                .clone()
                .handle(&catalogue, &event, common::at(0), &NoExternal);
            assert!(
                outcome.granted.contains(&c),
                "{} {} {:?}: {event:?}",
                adv.id,
                criterion.name,
                outcome.undecided.contains(&c),
            );
            earned += 1;
        }
    }
    assert!(earned > 1900, "{earned}");
    // The committed list: each needs a part of `unsupported.txt`.
    assert_eq!(
        blocked,
        [
            "minecraft:adventure/play_jukebox_in_meadows play_jukebox_in_meadows",
            "minecraft:adventure/voluntary_exile voluntary_exile",
            "minecraft:husbandry/repair_wolf_armor repair_wolf_armor",
            "minecraft:husbandry/silk_touch_nest silk_touch_nest",
        ]
    );
}

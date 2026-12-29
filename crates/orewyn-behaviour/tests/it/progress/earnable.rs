//! Every vanilla criterion can be earned through `Progress::handle`, apart from
//! those of the `impossible` trigger.

use crate::progress::common;
use crate::progress::witness;

use orewyn_behaviour::progress::predicate::NoExternal;
use orewyn_behaviour::progress::{Progress, Trigger, TriggerEvent};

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
    assert_eq!(blocked, Vec::<String>::new());
}

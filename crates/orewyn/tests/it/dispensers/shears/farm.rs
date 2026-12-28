//! A dispenser with a tool beside a mob, and two players who watch.

use crate::common::clock::InGame;
use std::collections::BTreeMap;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{EntityDataValue, ItemStack};
use orewyn::tools::testclient::{Other, Seen, TestClient};

use crate::common;
use common::building::{item, joined, start, state_of, world};
use common::worlds::{entity_kind, others_until, seen, until};

/// The metadata index of a dropped item's stack.
const STACK: u8 = 8;

pub(super) fn creative() -> String {
    world("creative", 0.5, None)
}

pub(super) struct Farm {
    pub(super) instance: Instance,
    /// Hears the sounds.
    pub(super) ann: TestClient,
    /// Sees the entities.
    pub(super) bob: TestClient,
    /// The mob in front of the dispenser.
    pub(super) mob: i32,
    /// The dropped stacks: the item and count of each item entity.
    lying: BTreeMap<i32, (i32, i32)>,
}

/// A mob of `kind` in the block at (2, 63, 0), with a dispenser beside it that holds one
/// `tool`.
pub(super) async fn farm(kind: &str, tool: &str, config: &str) -> Farm {
    let instance = start(config, "stone").await;
    let ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    instance.command(&format!(
        "setblock 3 63 0 dispenser[facing=west]{{Items:[{{Slot:0b,id:\"minecraft:{tool}\",count:1}}]}}"
    ));
    // With data: a sheep summoned without it has a random colour.
    instance.command(&format!("summon {kind} 2.5 63 0.5 {{}}"));
    let wanted = entity_kind(kind);
    let of = |o: &Other| match o {
        Other::Spawned { id, kind, .. } if *kind == wanted => Some(*id),
        _ => None,
    };
    let got = others_until(&mut bob, |got| got.iter().any(|o| of(o).is_some())).await;
    let mob = got.iter().find_map(of).unwrap();
    Farm {
        instance,
        ann,
        bob,
        mob,
        lying: BTreeMap::new(),
    }
}

/// The dispenser clicked: with its click, or with that of an empty one where it cannot act.
pub(super) fn fired(heard: &[Seen]) -> bool {
    heard
        .iter()
        .any(|s| matches!(s, Seen::LevelEvent(1_000 | 1_001, ..)))
}

impl Farm {
    /// Powers the dispenser once. Gives what is seen and the sounds heard.
    pub(super) async fn pulse(&mut self) -> (Vec<Other>, Vec<String>) {
        // Away from the drops, which a player near them would pick up.
        for (client, name) in [(&mut self.ann, "Ann"), (&mut self.bob, "Bob")] {
            self.instance.command(&format!("tp {name} 0.5 63 8.5"));
            client.others_in(Duration::from_millis(300)).await.unwrap();
        }
        self.instance.command("setblock 4 63 0 redstone_block");
        let mut heard = until(
            &mut self.ann,
            async |c: &mut TestClient, time| c.seen_for(time).await,
            fired,
        )
        .await;
        assert!(fired(&heard), "{heard:?}");
        heard.extend(seen(&mut self.ann, 500).await);
        let got = self.bob.others_in(Duration::from_secs(1)).await.unwrap();
        self.follow(&got);
        // The next pulse needs the power to be seen gone first.
        self.instance.command("setblock 4 63 0 air");
        while self.ann.block_at(4, 63, 0) != state_of("air") {
            seen(&mut self.ann, 100).await;
        }
        let names = heard.into_iter().filter_map(|s| match s {
            Seen::PlayedSound { name, category, .. } => Some(format!("{category} {name}")),
            _ => None,
        });
        (got, names.collect())
    }

    /// Keeps the stacks that lie around. Two that merge may show as one with a count of 2,
    /// so only the sum over what lies there says how much dropped.
    fn follow(&mut self, got: &[Other]) {
        let items = entity_kind("item");
        for other in got {
            match other {
                Other::Spawned { id, kind, .. } if *kind == items => {
                    self.lying.insert(*id, (0, 0));
                }
                Other::Removed(ids) => self.lying.retain(|id, _| !ids.contains(id)),
                Other::Described { id, values } => {
                    for value in values {
                        if let (
                            STACK,
                            EntityDataValue::ItemStack {
                                value: ItemStack::Stack { count, item, .. },
                            },
                        ) = value
                            && let Some(stack) = self.lying.get_mut(id)
                        {
                            *stack = (item.0, count.0);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    /// How many of each item have dropped, by the item's ID.
    pub(super) fn dropped(&self) -> BTreeMap<i32, i32> {
        let mut sum = BTreeMap::new();
        for &(item, count) in self.lying.values() {
            *sum.entry(item).or_default() += count;
        }
        sum
    }
}

/// `count` of one item, as [`Farm::dropped`] gives it.
pub(super) fn of_item(name: &str, count: i32) -> BTreeMap<i32, i32> {
    BTreeMap::from([(item(name), count)])
}

//! `describe` of `host:entities`: a client sees a block, an item and a text display
//! and an interaction entity that a plugin spawns (ADR i0189).

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use crate::common;

use std::time::Duration;

use common::clients::SCOPES;
use common::plugins;
use common::worlds::{TWO_WORLDS, join};
use orewyn::protocol::generated::types::EntityDataValue as Value;
use orewyn::tools::testclient::{Other, Seen, TestClient};

/// The messages up to and with `last`.
async fn until(client: &mut TestClient, last: &str) -> Vec<String> {
    let mut said = Vec::new();
    while said.last().is_none_or(|m| m != last) {
        match client.next_seen(Duration::from_secs(5)).await.unwrap() {
            Some(Seen::Message(m)) => said.push(m),
            Some(_) => {}
            None => break,
        }
    }
    said
}

/// The entity that appeared `x` blocks along, and the values it was told of last.
fn entity(seen: &[Other], x: f64) -> (i32, Vec<(u8, Value)>) {
    let id = seen
        .iter()
        .find_map(|o| match o {
            Other::Spawned { id, position, .. } if *position == (x + 0.5, 65.0, 4.5) => Some(*id),
            _ => None,
        })
        .unwrap_or_else(|| panic!("nothing at {x}: {seen:?}"));
    let mut values: Vec<(u8, Value)> = Vec::new();
    for o in seen {
        if let Other::Described { id: of, values: v } = o
            && *of == id
        {
            for (index, value) in v {
                values.retain(|(i, _)| i != index);
                values.push((*index, value.clone()));
            }
        }
    }
    (id, values)
}

fn value(values: &[(u8, Value)], index: u8) -> &Value {
    let found = values.iter().find(|(i, _)| *i == index);
    &found
        .unwrap_or_else(|| panic!("no value {index}: {values:?}"))
        .1
}

#[tokio::test]
async fn a_client_sees_the_display_and_interaction_entities_of_a_plugin() {
    for scope in SCOPES {
        let dir = plugins::package_of("orewyn_test_entities");
        let dir = if scope.is_empty() {
            dir
        } else {
            dir.set("test:entities", scope)
        };
        let instance = plugins::start(&dir, TWO_WORLDS).await;
        let (mut watcher, _) = join(&instance, "Bob").await;
        let (_ann, _) = join(&instance, "Ann").await;
        let (mut eve, _) = join(&instance, "Eve").await;
        let (said, seen) = tokio::join!(
            until(&mut eve, "displays done"),
            watcher.others_for(Duration::from_secs(3))
        );
        assert_eq!(said.iter().filter(|m| *m == "ok").count(), 4, "{said:?}");
        for line in [
            "a `block_display` has no `text`",
            "`item` of a `item_display` cannot be that",
            "`width` of a `interaction` cannot be that",
            "no entity 99 in this world",
        ] {
            assert!(said.iter().any(|m| m == line), "{scope}: {line}: {said:?}");
        }
        let seen = seen.unwrap();

        let (block, values) = entity(&seen, 11.0);
        assert!(matches!(value(&values, 23), Value::BlockState { value } if value.0 > 0));
        assert!(matches!(value(&values, 12),
            Value::Vector3 { value } if (value.x, value.y, value.z) == (2.0, 1.0, 0.5)));
        assert!(seen.contains(&Other::Removed(vec![block])), "{seen:?}");

        let (_, values) = entity(&seen, 12.0);
        assert!(matches!(value(&values, 23), Value::ItemStack { .. }));
        assert!(matches!(value(&values, 24), Value::Byte { value: 7 }));
        assert!(matches!(value(&values, 16), Value::Int { value } if value.0 == 0x0030_00F0));

        let (_, values) = entity(&seen, 13.0);
        let Value::Component { value: text } = value(&values, 23) else {
            panic!("{values:?}");
        };
        assert!(format!("{text:?}").contains("Closed"), "{text:?}");
        assert!(matches!(value(&values, 15), Value::Byte { value: 3 }));
        assert!(matches!(value(&values, 27), Value::Byte { value: 9 }));
        assert!(matches!(value(&values, 0), Value::Byte { value: 0x40 }));

        let (_, values) = entity(&seen, 14.0);
        assert!(
            matches!(value(&values, 8), Value::Float { value } if value.to_bits() == 2.0_f32.to_bits())
        );
        assert!(
            matches!(value(&values, 9), Value::Float { value } if value.to_bits() == 0.5_f32.to_bits())
        );
        assert!(matches!(value(&values, 10), Value::Boolean { value: true }));
        instance.shutdown().await;
    }
}

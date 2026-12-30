//! A dispenser puts a minecart on a rail, and a second player sees it (issue #1085).

use orewyn::tools::testclient::Other;

use crate::common::building::{joined, start, world};
use crate::common::worlds::{entity_kind, no_others_for, others_until};
use crate::minecarts::others;

#[tokio::test]
async fn a_dispenser_puts_each_kind_of_cart_on_a_rail_and_else_throws_it_out() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let _ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    // The item, what is set two blocks south of the floor, and where the cart appears from
    // the floor of the block in front. `None`: the item is thrown out.
    let cases = [
        ("minecart", "rail", Some(0.1)),
        ("chest_minecart", "rail[shape=ascending_south]", Some(0.6)),
        ("furnace_minecart", "below", Some(-0.9)),
        ("hopper_minecart", "rail", Some(0.1)),
        ("tnt_minecart", "rail", Some(0.1)),
        ("minecart", "air", None),
        ("command_block_minecart", "rail", Some(0.1)),
    ];
    let x = |i: usize| 2 + 3 * i32::try_from(i).unwrap();
    for (i, (item, front, _)) in cases.iter().enumerate() {
        let x = x(i);
        // A rail one block below the front needs the dispenser a block higher.
        let (y, rail) = match *front {
            "below" => {
                instance.command(&format!("setblock {x} 63 1 rail"));
                (64, "air")
            }
            other => (63, other),
        };
        // What holds up the high end of a slope.
        if rail.contains("ascending") {
            instance.command(&format!("setblock {x} {y} 2 stone"));
        }
        instance.command(&format!("setblock {x} {y} 1 {rail}"));
        instance.command(&format!(
            "setblock {x} {y} 0 dispenser[facing=south]{{Items:[{{Slot:0b,id:\"minecraft:{item}\",count:1}}]}}"
        ));
    }
    others(&mut bob, 500).await;
    for (i, (item, front, lift)) in cases.iter().enumerate() {
        let y = if *front == "below" { 64 } else { 63 };
        instance.command(&format!("setblock {} {y} -1 redstone_block", x(i)));
        let appeared = |o: &Other| matches!(o, Other::Spawned { .. });
        let got = others_until(&mut bob, |got| got.iter().any(appeared)).await;
        let spawned: Vec<(i32, (f64, f64, f64))> = got
            .iter()
            .filter_map(|o| match o {
                Other::Spawned { kind, position, .. } => Some((*kind, *position)),
                _ => None,
            })
            .collect();
        let [(kind, at)] = spawned[..] else {
            panic!("{item} {front}: {got:?}");
        };
        no_others_for(&mut bob, 500, appeared).await;
        let Some(lift) = lift else {
            assert_eq!(kind, entity_kind("item"), "{item} {front}");
            continue;
        };
        assert_eq!(kind, entity_kind(item), "{item} {front}");
        assert!(
            (at.0 - f64::from(x(i)) - 0.5).abs() < 0.01,
            "{item}: {at:?}"
        );
        // A cart on a slope starts to roll before it is seen.
        if !front.contains("ascending") {
            assert!((at.2 - 1.625).abs() < 0.01, "{item}: {at:?}");
            // A tick on the rail may settle it.
            let wanted = f64::from(y) + lift;
            assert!((at.1 - wanted).abs() < 0.11, "{item} {front}: {at:?}");
        }
    }
    instance.shutdown().await;
}

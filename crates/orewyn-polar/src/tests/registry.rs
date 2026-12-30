//! The block registry of the tests.

use orewyn_shared::world::BlockRegistry;

/// 300 states: air, stone, `log[axis]`, two grasses and 294 fillers, to reach direct palettes.
pub(super) fn blocks() -> BlockRegistry {
    let one = |id: u32| format!(r#"{{"states":[{{"id":{id},"default":true}}]}}"#);
    let mut report = vec![
        format!(r#""minecraft:air":{}"#, one(0)),
        format!(r#""minecraft:stone":{}"#, one(1)),
        r#""minecraft:log":{"states":[{"id":2,"properties":{"axis":"x"}},
            {"id":3,"default":true,"properties":{"axis":"y"}}]}"#
            .to_owned(),
        format!(r#""minecraft:short_grass":{}"#, one(4)),
        format!(r#""minecraft:dirt":{}"#, one(5)),
    ];
    report.extend((6..300).map(|i| format!(r#""minecraft:b{i}":{}"#, one(i))));
    BlockRegistry::from_report(&format!("{{{}}}", report.join(","))).unwrap()
}

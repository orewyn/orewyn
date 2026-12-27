//! Statuses, the registries and the seed.

use orewyn_shared::world::{
    BiomeRegistry, BlockRegistry, Status, StatusPlan, Step, java_hash, seed_from_text,
};

#[test]
fn a_status_plan_is_checked() {
    let plan = StatusPlan::new(vec![
        Step {
            status: Status::Noise,
            radius: 0,
            needs: Status::Empty,
            writes: false,
        },
        Step {
            status: Status::Features,
            radius: 1,
            needs: Status::Carvers,
            writes: false,
        },
    ])
    .ok();
    assert_eq!(plan.as_ref().map(StatusPlan::last), Some(Status::Features));
    assert_eq!(
        StatusPlan::decode(&plan.as_ref().map(StatusPlan::encode).unwrap_or_default()).ok(),
        plan
    );
    assert!(StatusPlan::new(vec![]).is_err());
    let falling = vec![
        Step {
            status: Status::Noise,
            radius: 0,
            needs: Status::Empty,
            writes: false,
        },
        Step {
            status: Status::Biomes,
            radius: 0,
            needs: Status::Empty,
            writes: false,
        },
    ];
    assert!(StatusPlan::new(falling).is_err());
    let needs_itself = vec![Step {
        status: Status::Noise,
        radius: 1,
        needs: Status::Noise,
        writes: false,
    }];
    assert!(StatusPlan::new(needs_itself).is_err());
    assert_eq!(StatusPlan::single(Status::Features).steps().len(), 1);
}

#[test]
fn status_names_round_trip_in_order() {
    for (i, s) in Status::ALL.into_iter().enumerate() {
        assert_eq!(Status::from_name(s.name()), Some(s));
        assert_eq!(Status::from_u8(u8::try_from(i).unwrap_or(0)), Some(s));
    }
    assert!(Status::Light < Status::Full);
}

const REPORT: &str = r#"{
  "minecraft:air": {"states": [{"id": 0, "default": true}]},
  "minecraft:stone": {"states": [{"id": 1, "default": true}]},
  "minecraft:oak_log": {"properties": {"axis": ["x","y","z"]}, "states": [
    {"id": 2, "properties": {"axis": "x"}},
    {"id": 3, "default": true, "properties": {"axis": "y"}},
    {"id": 4, "properties": {"axis": "z"}}]}
}"#;

#[test]
fn the_block_registry_reads_the_report_and_keeps_its_ids() {
    let r = BlockRegistry::from_report(REPORT).expect("report");
    assert_eq!(r.state_count(), 5);
    assert_eq!(r.state_id("minecraft:stone", &[]), Some(1));
    assert_eq!(r.state_id("minecraft:oak_log", &[]), Some(3));
    assert_eq!(r.state_id("minecraft:oak_log", &[("axis", "z")]), Some(4));
    assert_eq!(r.state_id("minecraft:oak_log", &[("axis", "w")]), None);
    assert_eq!(r.block_name(2), Some("minecraft:oak_log"));
    assert!(r.is_air(0) && !r.is_air(1));
    assert_eq!(r.global_bits(), 3);
}

#[test]
fn a_report_with_a_gap_or_a_repeat_is_refused() {
    let gap = r#"{"a:b": {"states": [{"id": 0}, {"id": 2}]}}"#;
    assert!(BlockRegistry::from_report(gap).is_err());
    let twice = r#"{"a:b": {"states": [{"id": 0}, {"id": 0}]}}"#;
    assert!(BlockRegistry::from_report(twice).is_err());
    assert!(BlockRegistry::from_report("[]").is_err());
}

#[test]
fn the_biome_registry_follows_the_given_order() {
    let r = BiomeRegistry::new(vec![
        "minecraft:plains".into(),
        "minecraft:desert".into(),
        "minecraft:ocean".into(),
    ]);
    assert_eq!(
        (r.id("minecraft:ocean"), r.name(1), r.global_bits()),
        (Some(2), Some("minecraft:desert"), 2)
    );
}

#[test]
fn text_seeds_hash_like_java() {
    assert_eq!(seed_from_text("12345"), Some(12345));
    assert_eq!(seed_from_text(" -7 "), Some(-7));
    assert_eq!(seed_from_text(""), None);
    // "orewyn".hashCode() in Java is 3327611; "Hello".hashCode() is 69609650.
    assert_eq!(java_hash("Hello"), 69_609_650);
    assert_eq!(seed_from_text("Hello"), Some(69_609_650));
    assert_eq!(java_hash("polygenelubricants"), i32::MIN);
}

/// Every state against vanilla's own answers in `reports/block_flags.json` (bit 0 is air, bit
/// 10 is a fluid). Says so and passes when `cargo xtask extract-data` has not run.
#[test]
fn air_and_fluid_match_the_vanilla_block_flags() {
    let dir = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../data/vanilla/26.4.1/reports/"
    );
    let read = |name: &str| std::fs::read_to_string(format!("{dir}{name}"));
    let (Ok(blocks), Ok(flags)) = (read("blocks.json"), read("block_flags.json")) else {
        eprintln!("note: no vanilla data; run `cargo xtask extract-data`");
        return;
    };
    let registry = BlockRegistry::from_report(&blocks).unwrap();
    let flags: Vec<u64> = serde_json::from_str(&flags).unwrap();
    assert_eq!(flags.len(), registry.state_count());
    for (id, flags) in (0..).zip(flags) {
        let name = registry.block_name(id);
        assert_eq!(registry.is_air(id), flags & 1 != 0, "{name:?}");
        assert_eq!(registry.is_fluid(id), flags & (1 << 10) != 0, "{name:?}");
    }
}

#[test]
fn a_step_that_writes_its_neighbours_keeps_the_mark_and_needs_some() {
    let writing = |status, radius, needs| {
        StatusPlan::new(vec![Step {
            status,
            radius,
            needs,
            writes: true,
        }])
    };
    let plan = writing(Status::Features, 1, Status::Carvers).expect("a plan");
    assert_eq!(StatusPlan::decode(&plan.encode()).expect("decodes"), plan);
    assert!(writing(Status::Features, 0, Status::Carvers).is_err());
    assert!(writing(Status::Features, 1, Status::Empty).is_err());
    assert!(writing(Status::Full, 1, Status::Features).is_err());
}

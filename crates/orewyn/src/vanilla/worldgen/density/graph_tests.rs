//! Sharing and the 2D cache must not change a value.

use std::path::Path;

use serde_json::{Value, json};

use super::{Sampler, compile, compile_all};
use crate::vanilla::worldgen::data::WorldgenData;
use crate::vanilla::worldgen::state::{Anchors, RandomState};
use crate::vanilla::worldgen::volume::Volume;

fn state() -> RandomState {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1");
    assert!(
        dir.exists(),
        "no vanilla data: run `cargo xtask extract-data`"
    );
    RandomState::new(WorldgenData::new(&dir), 7, Anchors::OVERWORLD)
}

fn flat_noise() -> Value {
    json!({"type": "noise", "noise": "minecraft:temperature", "xz_scale": 0.25, "y_scale": 0.0})
}

#[test]
fn equal_parts_are_one_node() {
    let state = state();
    let twice = json!({"type": "add", "left": flat_noise(), "right": flat_noise()});
    let [a, b] = compile_all(&state, [&twice, &flat_noise()]).expect("compile");
    // The noise and the sum: nothing else.
    assert_eq!(a.graph.len(), 2);
    assert!(a.graph.y_free(b.root));
}

#[test]
fn a_column_value_is_the_same_as_each_point() {
    let state = state();
    let y = json!({"type": "gradient", "axis": "y", "from_coordinate": -64,
        "from_value": 1.0, "to_coordinate": 320, "to_value": -1.0});
    let mixed = json!({"type": "add", "left": y, "right": flat_noise()});
    let [mixed, flat] = compile_all(&state, [&mixed, &flat_noise()]).expect("compile");
    let alone = compile(&state, &flat_noise()).expect("compile");
    let volume = Volume::new([3, 9, 3], [-7, -12, 40]);
    let [shared_mixed, shared_flat] = Sampler::sample_volumes(&[mixed.clone(), flat], &volume);
    let mut own = vec![0.0; volume.size()];
    alone.sample_volume(&mut own, &volume);
    assert_eq!(shared_flat, own);
    for x in 0..volume.size_x {
        for z in 0..volume.size_z {
            for y in 0..volume.size_y {
                let (bx, by, bz) = (volume.block_x(x), volume.block_y(y), volume.block_z(z));
                let want = mixed.sample_value(bx, by, bz);
                assert_eq!(shared_mixed[volume.index(x, y, z)], want);
            }
        }
    }
}

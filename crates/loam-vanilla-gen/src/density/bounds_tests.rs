//! A bound must never be below a value in its box.

use std::path::Path;

use super::{Bounds, compile};
use crate::data::WorldgenData;
use crate::state::{Anchors, RandomState};
use crate::volume::Volume;

#[test]
fn vein_bounds_hold_and_skip_most_cells() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1");
    assert!(
        dir.exists(),
        "no vanilla data: run `cargo xtask extract-data`"
    );
    let data = WorldgenData::new(&dir);
    let state = RandomState::new(data, 1, Anchors::OVERWORLD);
    let (mut skipped, mut cells) = (0, 0);
    for name in ["copper_density", "iron_density"] {
        let reference = serde_json::Value::from(format!("minecraft:overworld/ore_vein/{name}"));
        let sampler = compile(&state, &reference).expect("compile");
        for (cx, cz) in [(0, 0), (37, -12), (-300, 500), (1000, 1000)] {
            let chunk = Volume::new([16, 384, 16], [cx * 16, -64, cz * 16]);
            let mut all = vec![0.0; chunk.size()];
            sampler.sample_volume(&mut all, &chunk);
            let mut bounds = Bounds::new(sampler.clone(), chunk);
            for (x, y, z) in
                (0..4).flat_map(|x| (0..48).flat_map(move |y| (0..4).map(move |z| (x, y, z))))
            {
                let cell = Volume::new(
                    [4, 8, 4],
                    [chunk.min_x + x * 4, -64 + y * 8, chunk.min_z + z * 4],
                );
                let upper = bounds.upper(&cell);
                let mut values = vec![0.0; cell.size()];
                sampler.sample_volume(&mut values, &cell);
                for (i, value) in values.iter().enumerate() {
                    assert!(*value <= upper, "{name} {cell:?}: {value} above {upper}");
                    let (lx, ly, lz) = (i / 32, i % 8, i / 8 % 4);
                    let whole = chunk.index(
                        x as usize * 4 + lx,
                        y as usize * 8 + ly,
                        z as usize * 4 + lz,
                    );
                    assert_eq!(value.to_bits(), all[whole].to_bits(), "{name} {cell:?}");
                }
                skipped += usize::from(upper <= 0.0);
                cells += 1;
            }
        }
    }
    assert!(skipped * 10 > cells * 8, "skipped {skipped} of {cells}");
}

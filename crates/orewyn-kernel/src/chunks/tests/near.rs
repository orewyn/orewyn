use std::sync::Arc;

use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::behaviour::BlockView;
use orewyn_shared::world::physics::BlockReader;

use super::mock::{Memory, Test};
use super::{Pool, origin, providers, run, settings, world};

/// What a hook or physics reads through its view is what the world holds, also after the view has
/// remembered another chunk or section, and outside the loaded and buildable world.
#[test]
fn a_near_view_reads_what_the_world_holds() {
    let (generator, mem) = (
        Arc::new(Test { calls: 0.into() }),
        Arc::new(Memory::default()),
    );
    let mut w = world(providers(&generator, &mem), settings());
    run(&mut w, &Pool::single(), &origin(), 20);
    assert!(w.full(ChunkPos { x: 0, z: 0 }).is_some());
    let near = w.near();
    let columns = [0, 1, 15, 16, 0, -1, -16, -17, 400];
    let heights = [
        -64,
        -63,
        -62,
        -49,
        -48,
        -64,
        -33,
        -32,
        -65,
        i32::MIN,
        i32::MAX,
    ];
    for x in columns {
        for y in heights {
            for z in columns {
                let at = [x, y, z];
                assert_eq!(near.state(at), w.state(at), "state at {at:?}");
                assert_eq!(near.block(x, y, z), w.state(at), "block at {at:?}");
                assert_eq!(near.light(at), w.light(at), "light at {at:?}");
                assert_eq!(near.biome(at), w.biome(at), "biome at {at:?}");
            }
        }
    }
}

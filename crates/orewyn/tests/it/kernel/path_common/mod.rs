//! Helpers of the pathfinding tests.
#![allow(dead_code, reason = "each test file uses some of them")]

use orewyn::kernel::EntityId;
use orewyn::kernel::path::{MapWorld, Mode, Mover, Path, PathRequest, Scratch, find_path};
use orewyn_shared::world::BlockPos;

/// A block position.
pub fn at(x: i32, y: i32, z: i32) -> BlockPos {
    BlockPos { x, y, z }
}

/// A request from the middle of the cell `from` for a zombie-sized walker, or
/// a small swimmer or flyer.
pub fn request(mode: Mode, from: BlockPos, to: BlockPos) -> PathRequest {
    let pos = [
        f64::from(from.x) + 0.5,
        f64::from(from.y),
        f64::from(from.z) + 0.5,
    ];
    let height = match mode {
        Mode::Walk | Mode::Climb => 1.95,
        _ => 0.6,
    };
    PathRequest {
        entity: EntityId(1),
        mover: Mover::new(mode, pos, 0.6, height),
        targets: vec![to],
        reach: 0,
    }
}

/// The path of a request that must have one.
pub fn path(world: &MapWorld, request: &PathRequest) -> Path {
    find_path(world, request, &mut Scratch::default()).expect("a path")
}

/// The blocks of a path.
pub fn cells(path: &Path) -> Vec<BlockPos> {
    path.nodes.iter().map(|n| n.pos).collect()
}

/// A stone floor at y 0 and the same layer repeated above it.
pub fn walled(layer: &[&str], height: usize) -> MapWorld {
    let width = layer[0].len();
    let row = "#".repeat(width);
    let floor: Vec<&str> = layer.iter().map(|_| row.as_str()).collect();
    let mut layers: Vec<&[&str]> = vec![&floor];
    layers.extend(std::iter::repeat_n(layer, height));
    MapWorld::new(&layers)
}

# The kit: shapes and other helpers

Preview: this API changes before 0.7.3.

`loam::kit` holds helpers that plugins on other platforms take from shared libraries. A kit helper computes and never calls the host: it gives you positions, points or a yes or no, and you hand them to whatever host call consumes them. The same input gives the same output on every instance and in every replay. Why each helper exists, and what still waits for host features, is in [the kit design](../../design/sdk-kit.md).

## Positions

`kit::geom::BlockPos` is a block position and `kit::geom::Vec3` a point in blocks. `Vec3::rotate_yaw` turns a point the way a player turns: 0 faces south, 90 faces west.

## Shapes

`kit::shapes` gives the block positions of a shape, ordered by `y`, then `z`, then `x`. `Fill::Hollow` keeps only the blocks that touch the outside.

```rust
use loam::kit::geom::BlockPos;
use loam::kit::shapes::{self, Fill, TooLarge};

fn arena(centre: BlockPos) -> Result<usize, TooLarge> {
    let dome = shapes::sphere(centre, 12.5, Fill::Hollow)?;
    let floor = shapes::cylinder(centre, 12.5, 1, Fill::Solid)?;
    let frame = shapes::edges(centre.offset(-2, 0, -2), centre.offset(2, 4, 2))?;
    let beam = shapes::line(centre, centre.offset(0, 12, 0))?;
    Ok(dome.len() + floor.len() + frame.len() + beam.len())
}
# assert!(arena(BlockPos::new(0, 64, 0)).is_ok());
```

| Function | Shape |
|---|---|
| `cuboid(a, b, fill)` | The box from `a` to `b`, both included |
| `walls(a, b)` | The four vertical sides of the box |
| `edges(a, b)` | The twelve edges of the box |
| `sphere(centre, radius, fill)` | Offsets at most `radius` long; 1 gives 7 blocks, 2.5 a round ball |
| `cylinder(base, radius, height, fill)` | Standing on `base`; hollow is the side wall only |
| `circle(centre, radius)` | A horizontal ring one block thick |
| `line(from, to)` | From `from` to `to`, in order |

A shape whose bounding box holds more than `shapes::MAX_VOLUME` blocks, or which yields more than `shapes::MAX_BLOCKS`, returns `TooLarge` at once: a plugin call has a deadline ([limits](limits.md)). Split a large build across ticks.

Placing the blocks needs block placing in the host (0.2.1).

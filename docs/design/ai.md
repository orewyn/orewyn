# AI

Status: pathfinding and the movement of mobs that walk ([ADR i0206](../adr/i0206-living-entities-on-physics.md)) are built (milestone 0.3.2, in part). Goals, brains and spawning are not.

## Pathfinding

A native service in `orewyn::kernel::path` ([ADR 0219](../adr/0219-pathfinding-as-a-batched-service.md)).

| Piece | What it does |
|---|---|
| `PathWorld` | The world as pathfinding sees it: a `PathBlock` for each position, and box collisions. `MapWorld` draws one from ASCII layers for tests |
| `Mover` | A mob's size, position, mode (walk, swim, fly, climb), flags and costs (`Malus`) |
| `find_path` | One search with vanilla's A*: the path, partial if the target cannot be reached |
| `PathService` | Queue, limit of visited nodes per tick, pool jobs, cache, outcomes in entity-ID order |

Numbers are those of the 26.4.1 classes. The tests assert paths that follow from those rules; they are not compared with a running vanilla server.

The default `PathWorld::collides` treats every collision shape as full width. It will use the physics shapes of 0.2.0.

### Cost

`cargo bench -p orewyn --bench path`, walkers on a 128 by 128 field with walls, target 10 blocks away, cache off, on a shared 4-core machine under load: 18 to 35 µs a request (about 29 visited nodes), 0.6 to 1.2 µs a node. The cost grows linearly from 100 to 10,000 requests; the spread between runs is larger than the difference between 1 and 4 workers on that machine. Vanilla was not measured.

A budget of 5,000 nodes a tick is then 3 to 6 ms of one core. The default budget will be chosen with the mob benchmarks.

## Where the code of a mob lives

Not built yet; decided in [ADR 0670](../adr/0670-the-vanilla-mobs-are-a-native-module.md).

| Code | Place |
|---|---|
| The mob engine: movement, goals, brains, sensors, paths, spawning | The kernel side; third-party mobs reach it through `orewyn::mobs` of the SDK |
| Behaviours that vanilla mobs share: breeding, growth, taming, following, panic, leashing, anger | The module `mobs::behaviour` of the vanilla module, native; it names no mob |
| One vanilla mob | A module of `mobs` in the vanilla module, native, with its own ID `vanilla:mobs/<name>` |
| A third-party mob | A WebAssembly extension |

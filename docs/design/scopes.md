# Parallelism

Each plugin runs once on an instance ([ADR i1582](../adr/i1582-each-plugin-runs-once.md)). There are no scopes: one copy gets the events, rows and calls of every world where the admin enables the plugin (`worlds = [...]`, [plugins](plugins.md)).

What runs in parallel:

- Regions tick on a work-stealing thread pool. With 1 core there is 1 worker and no lock cost ([ADR 0067](../adr/0067-the-single-worker-path.md)).
- Different plugins run in parallel. Plugins that call each other run in one lane, in a fixed order, so they need no locks ([ADR 0073](../adr/0073-lanes-and-snapshot-phases.md)).
- Heavy jobs run as pool jobs: compression, pathfinding, loading, saving. Generation and lighting run on threads beside the ticks ([ADR i1505](../adr/i1505-chunks-are-made-beside-the-ticks.md)).
- I/O threads encode and compress packets.
- Plugins cannot start threads.

One plugin handles its calls one at a time, so a plugin with heavy work for many worlds does it on one core. Generators and jobs are the exception: they run in copies of their own beside the ticks.

Tick phases. A barrier separates each phase: prepare (on the tick thread: positions, merges, splits), decide, apply (on the tick thread) and react. Each phase reads a snapshot and applies its writes after it ends, in plugin-ID order, so a phase gives the same result on one worker and on many. A replay recorded with one `tick.workers` plays back with any other.

## Regions

Regions are how the instance splits the simulation of a world. A plugin does not see them.

- A region is a set of sections. A section is 8 × 8 chunks (128 blocks).
- A player keeps the sections of its footprint active: the chunks within `regions.simulation-distance-chunks` (default 10; [ADR i0794](../adr/i0794-settings-of-the-worlds.md)). A loaded redstone circuit that reaches into a footprint keeps its other sections active too ([ADR i0236](../adr/i0236-circuit-sections-are-active.md)).
- Two regions merge at once when they come nearer than a buffer, which is wider than the largest interaction in one tick. A region splits only after a gap stays for `regions.split-delay-ticks` (default 600), with the keys of [ADR 0065](../adr/0065-region-merge-split-and-keys.md).
- A region is a partition of the world by membership ([ADR 0072](../adr/0072-regions-are-partitions-by-membership.md)).

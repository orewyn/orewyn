# Parallelism

Each plugin runs once on an instance ([ADR i1582](../adr/i1582-each-plugin-runs-once.md)). There are no scopes: one copy gets the events, rows and calls of every world where the admin enables the plugin (`worlds = [...]`, [plugins](plugins.md)).

What runs in parallel:

- The kernel runs on a work-stealing thread pool. With 1 core there is 1 worker and no lock cost ([ADR 0067](../adr/0067-the-single-worker-path.md)).
- Different plugins run in parallel. Plugins that call each other run in one lane, in a fixed order, so they need no locks ([ADR 0073](../adr/0073-lanes-and-snapshot-phases.md)).
- Heavy jobs run as pool jobs: compression, pathfinding, loading, saving. Generation and lighting run on threads beside the ticks ([ADR i1505](../adr/i1505-chunks-are-made-beside-the-ticks.md)).
- I/O threads encode and compress packets.
- Plugins cannot start threads.

One plugin handles its calls one at a time, so a plugin with heavy work for many worlds does it on one core. Generators and jobs are the exception: they run in copies of their own beside the ticks.

Tick phases. A barrier separates each phase: prepare (on the tick thread: positions, active sections), decide, apply (on the tick thread) and react. Each phase reads a snapshot and applies its writes after it ends, in plugin-ID order, so a phase gives the same result on one worker and on many. A replay recorded with one `tick.workers` plays back with any other.

## Active sections

The kernel simulates the active sections of each world. A plugin does not see them.

- A section is 8 × 8 chunks.
- A player keeps the sections of its footprint active: the chunks within `regions.simulation-distance-chunks` (default 10; [ADR i0794](../adr/i0794-settings-of-the-worlds.md)). A loaded redstone circuit that reaches into a footprint keeps its other sections active too ([ADR i0236](../adr/i0236-circuit-sections-are-active.md)).
- The kernel does not group them into regions ([ADR i1583](../adr/i1583-the-kernel-keeps-active-sections-not-regions.md)).

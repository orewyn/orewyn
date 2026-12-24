# 0370. Served chunks are decorated once, in a colour order

Status: accepted (its dev build optimisation is changed by [ADR i555](i0555-dev-builds-are-not-optimised.md))

## Context

Features write into the 3 by 3 chunks around the chunk that they decorate and read what is there, so the blocks at a chunk border depend on the order in which chunks are decorated. Vanilla uses the order in which its generation tasks run, so one seed has no single right answer there. The served world decorated the 9 chunks around each request from bare terrain and kept one: each chunk cost 9 decorations, and two neighbours could disagree about a border, because each was made with its own order.

## Decision

- **The order.** A chunk has one of 9 colours, by `x mod 3` and `z mod 3`, and all chunks of a colour are decorated before any of the next colour. Chunks of one colour are 3 apart and never touch the same chunk, so the order is total where it matters. The colours go in the order `0, 1, 2, 4, 5, 3, 7, 6, 8` of `(x mod 3) * 3 + z mod 3`: of all 9! orders, it needs the fewest decorations for one chunk, 84.
- **A decoration is a value.** It depends on the terrain of its 3 by 3 chunks and on the earlier decorations within 2 chunks. What it changed (block states and post processing marks) is kept and written into fresh copies of the terrain. A served chunk is its terrain plus the changes of the 9 decorations around it, in order.
- **Shared by the workers.** Each value is made once, by whichever worker asks first. A worker takes what is ready and that no other worker is making, then waits. A decoration only ever waits for an earlier colour, so no two workers wait for each other.
- **Bounded.** 1,024 packed terrain chunks and 2,048 decorations are kept, the oldest going first. A dropped value is made again and is the same.
- **`orewyn-vanilla` is optimised in dev builds** (`opt-level = 2`), so that tests that join a generated world stay short.

## Consequences

- A served chunk is byte for byte the chunk of one world that decorates every chunk once in this order, on 1 worker or many, whatever was asked before. A test checks both.
- Each chunk of an explored area is decorated once. The edge of the area costs more: the first chunk of a world needs 84 decorations (radius 11), which holds up the first join for some seconds on one core.
- Whatever decoration writes into `ChunkData` must also be part of `ChunkChanges`, or a served chunk loses it. This holds for block entities when they land.
- A decoration must depend only on the seed, its position and the blocks that it reads: no state kept from an earlier call, as some vanilla structure pieces keep.
- The order is not the one a vanilla server would have used for the same requests. The parity check does not use it.

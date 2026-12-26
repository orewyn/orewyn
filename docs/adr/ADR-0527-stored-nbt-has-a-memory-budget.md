# ADR-0527. Stored NBT has a memory budget

## Context

A list of small elements decodes to many times its bytes, so a small file of a world that someone else made could take several GiB.

## Decision

- One stored NBT value may take 100 MiB of decoded memory, counted with the costs of network NBT, as vanilla reads `level.dat`. The one stored reader of `orewyn::wire` applies it.
- A structure file decompresses to at most 8 MiB, on every path that reads one.
- There is no config key.

## Consequences

- A file over the budget is refused as other malformed NBT is.
- The count is an estimate, so the process can take a few times 100 MiB before it refuses. The budget does not limit how many chunks are loaded.
- The reader of `orewyn_shared::nbt` has no budget: plugins run it inside their memory limit.

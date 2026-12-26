# i1417. Stored NBT has a memory budget

Status: accepted

## Context

NBT from the network is read within 2 MiB of decoded memory, as vanilla counts it. NBT from a
file had no budget. Decompression stops at 256 MiB, but a list of small elements decodes to many
times its bytes, so a chunk, `level.dat`, player file or structure file of about 1 MiB could take
several GiB. The admin installs worlds and data files that others made.

## Decision

One stored NBT value may take 100 MiB of decoded memory, counted with the costs of network NBT.
This is the quota with which vanilla reads `level.dat`. The one stored reader of
`orewyn::wire` applies it, so no caller can leave it out. A structure file also decompresses to
at most 8 MiB, on every path that reads one.

There is no config key: no real world file comes near the budget.

## Consequences

A file over the budget is refused as other malformed NBT is. The count is an estimate, so the
process can take a few times 100 MiB for a hostile value before it refuses it. The budget holds
for one value: it does not limit how many chunks are loaded.

The reader of `orewyn_shared::nbt` is not changed. Plugins run it, inside their memory limit.

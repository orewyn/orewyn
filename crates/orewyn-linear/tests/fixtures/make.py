"""Writes the fixtures with the reference tools (mclinear.py of the linearv2 branch).

Each chunk is a named compound with its position; no game data."""
import os, struct, sys
sys.path.insert(0, "/tmp/linear-ref")
import mclinear

def nbt(x, z):
    def name(n): return struct.pack(">H", len(n)) + n.encode()
    return (b"\x0a" + name("") + b"\x03" + name("xPos") + struct.pack(">i", x)
            + b"\x03" + name("zPos") + struct.pack(">i", z) + b"\x00")

stored = [(0, 0), (1, 0), (0, 1), (17, 9), (31, 31)]
chunks = [None] * 1024
timestamps = [0] * 1024
for x, z in stored:
    chunks[x + 32 * z] = mclinear.Chunk(nbt(x, z), x, z)
    timestamps[x + 32 * z] = 1700000000 + x
region = mclinear.Region(chunks, 0, 0, 1700000000, timestamps)
out = sys.argv[1]
for folder, write in (("v1", mclinear.write_region_linear), ("v3", mclinear.write_region_linear_v2)):
    os.makedirs(f"{out}/{folder}", exist_ok=True)
    write(f"{out}/{folder}/r.0.0.linear", region)

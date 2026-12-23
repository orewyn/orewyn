# 0610. The recorder refuses the world of a failed server

Status: accepted

## Context

The vanilla server can run out of memory while it records, keep going or stop, and leave an incomplete world. The recorder ignored the exit status and the log, so such a world became a reference. The parity checks then report differences that orewyn's generator did not make, as happened with mangrove swamp trees.

## Decision

Stopping a reference server fails if it did not exit cleanly or its log holds `java.lang.OutOfMemoryError`. The recorder gives each server 8 GB of heap through `JDK_JAVA_OPTIONS`, unless that variable is already set. A structures recording also holds a mangrove swamp, which `anvil_mangrove_parity` compares in whole chunks.

## Consequences

A short machine gets a failed recording in place of a wrong one. The structures recording of seed 424242424242 has 25 more chunks.

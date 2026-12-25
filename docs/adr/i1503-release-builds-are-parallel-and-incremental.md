# i1503. Release builds are parallel and incremental

Status: accepted

## Context

A clean release build of the `orewyn` binary took 15 minutes on a 4-core cloud machine (Xeon 2.1 GHz), and about 13 of them again after any change to the `orewyn` crate. Since [ADR i0313](i0313-four-crates.md) that crate is almost all of the code, and the release profile compiled it with one codegen unit, so both its compilation (7.5 minutes) and the link-time optimisation of the binary (5.4 minutes) ran largely on one core. The owner ruled out splitting the crate again.

## Decision

The release profile uses 16 codegen units and incremental compilation, and keeps thin link-time optimisation. The `bench` and `gate` profiles inherit both.

Measured on the same machine. Server speed is the CPU time of the instance in `world:explore-vanilla` with 4 players, five paired runs, as a ratio to the old profile.

| Release build of `orewyn` | From clean | After a change in `orewyn` | CPU time of the instance |
|---|---|---|---|
| 1 codegen unit, thin LTO (before) | 15.2 min | about 13 min | 1.00 |
| 16 codegen units, thin LTO | 8.3 min | not measured | 1.00 |
| 16 codegen units, thin LTO, incremental | 7.9 min | 3.5 min | 1.00 |
| 16 codegen units, no LTO | 6.8 min | not measured | 1.14 |

`core:walkers` showed no difference between the three builds.

Not chosen:

- **No link-time optimisation:** terrain generation costs about 14% more CPU.
- **A shared compiler cache (sccache):** it saves only the dependencies of a fresh checkout, about 2 minutes, and cannot cache the link. The owner did not want it.
- **Splitting the crate:** ruled out by the owner.
- **Slimming generic code:** the debug build of the library is 8.7 million lines of LLVM IR with no function above 0.1% of it (`cargo llvm-lines`), so there is no single large cut.

## Consequences

- A release build from clean takes a little over half as long, and a rebuild after a change about a quarter.
- `target/release` holds an incremental cache of a few GB.
- After a change, most of a release build is now the link of the binary (about 3 minutes).
- A clean dev build is still mostly the compiler front end of the `orewyn` crate, which stable Rust runs on one core.

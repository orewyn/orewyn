# 0670. The shared mob behaviours are a module of the mob plugin crate

Status: accepted

## Context

Breeding, growth, taming, following, panic, leashing and anger are used by most of the vanilla mobs. The prompt of [0.3.3](../milestones/0.3.3.md) asks for one library crate for them, and [ADR 0222](0222-fewer-crates.md) allows a new crate only for a reason that a module cannot meet. The choices were a module beside the native vanilla providers, a new library crate, or a module of the crate that holds the mobs.

What decides it:

- The mobs are extensions, so they are WebAssembly. One crate and one WebAssembly file supply every `vanilla:mobs/<name>` ([plugins](../design/plugins.md)). That crate is needed in any case, because it is another compile target.
- The behaviours sit on the mob engine, which plugins reach through `orewyn::mobs` of the SDK. The vanilla providers (`orewyn-vanilla`) are native and may not know the plugin model, so a behaviour there could not use the engine without breaking that rule.
- Every known user, from 0.3.3 to 0.3.7, is a mob in that one crate. No user must link the behaviours without the mobs.

## Decision

- The shared behaviours are the module `behaviour` of the one mob plugin crate, with one submodule for each behaviour and a documented API. They get no library crate, and they do not go into the native vanilla code.
- The mobs of 0.3.3 to 0.3.7 are modules of the same crate, one for each mob, each with its own `[[plugin]]` table and ID.
- A mob uses `behaviour`. `behaviour` never names a mob; what differs between mobs is a parameter. `cargo xtask check` enforces this with a row in the module rules of `xtask/src/layering`.
- The engine (movement, goals, brains, sensors, paths, spawning) stays outside, behind `orewyn::mobs`. Code goes into the engine if a third-party mob needs it to work at all, and into `behaviour` if it is a rule of vanilla creatures.
- The mob plugin crate is `crates/orewyn-mobs` in this repository, one more crate beside the four of #313. The owner chose this over a repository of its own (#347), so that one pull request can change the engine and a mob together.

## Consequences

- The workspace has one crate more than the limit of #313, for the mobs, and none for the behaviours. The issue that builds the behaviours (#212) creates the crate, its row in the project map of `AGENTS.md` and the module rule.
- A third-party plugin cannot use the behaviours. When one needs them, they move to `orewyn::mobs`; the rule that they name no mob keeps that a move of files.
- The measurement of 0.3.2 may put the goal selector in a native service. The behaviours then still declare their goals and make their decisions in the plugin, so this stands. If it moves the decisions themselves to native code, this decision must be made again.

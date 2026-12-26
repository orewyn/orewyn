# i0312. Screenshots of a running instance

Status: superseded by i1801

## Context

An agent that builds a place with [mortise](https://github.com/orewyn/mortise) wants a picture with real textures and light. The [client check](0600-the-client-check-drives-the-real-client.md) already drives the real client, but only on an instance it starts, through fixed steps.

## Decision

`cargo xtask screenshot` uses the same downloads, launcher and Java agent to join an instance that is already running, as the player `orewyn_camera`. It starts no instance, changes no world and moves no player: whoever wants another view moves `orewyn_camera`, for example with mortise's `camera` tool.

With `--follow` the client stays joined and takes one screenshot for each path on standard input, so the camera can move in between. A screenshot waits until the client has built every section it can see and no chunk has come or gone for three seconds. The HUD is hidden.

The tool stays a developer task of this repository, not a binary of its own: it needs a JDK to compile the agent, and Mojang's client, which orewyn never ships (ADR 0012).

## Consequences

The instance must run in offline mode, because the client has no account. A new Minecraft version can stop the agent compiling, for both tasks alike. Agents without a checkout of orewyn cannot use the tool.

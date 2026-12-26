# ADR-0311. Take screenshots of a running instance with the real client

## Context

A picture with real textures and light of what a running instance holds needs the real client, which the client check ([ADR-0223](ADR-0223-the-client-check-drives-the-real-client.md)) drives only on an instance that it starts itself.

## Decision

`cargo xtask screenshot` uses the downloads, launcher and Java agent of the client check to join a running instance as the player `orewyn_camera`. It starts no instance, changes no world and moves no player: whoever wants another view moves `orewyn_camera`.

With `--follow` the client stays joined and takes one screenshot for each path on standard input. A screenshot waits until the client has built every section it can see and no chunk has come or gone for three seconds. The HUD is hidden.

It is a developer task of this repository, not a binary of its own: it needs a JDK to compile the agent, and Mojang's client, which orewyn never ships ([ADR-0011](ADR-0011-vanilla-data-not-committed.md)).

## Consequences

The instance must run in offline mode, because the client has no account. A new Minecraft version can stop the agent compiling. It needs a checkout of orewyn.

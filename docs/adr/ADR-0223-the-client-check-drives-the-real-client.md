# ADR-0223. The client check drives the real client with a Java agent

## Context

orewyn's test client shares orewyn's packet definitions and does not predict movement, blocks or containers as the game does. Window events depend on focus, mouse grab and render speed.

## Decision

- `cargo xtask client-check` starts an instance and the real client, and loads `crates/orewyn/java/ClientDriver.java` into the client as a Java agent. The agent changes no class. It presses the client's own key mappings, calls what the container screens call and reads what the client holds. The script and the assertions are in Rust, and talk to the agent over a local socket.
- The client, its libraries and its assets come from Mojang, checked by SHA-1, and stay in `.cache/` ([ADR-0011](ADR-0011-vanilla-data-not-committed.md)). It draws in software on a virtual display. The task needs `--accept-eula`.
- The check is run by hand, not by `cargo xtask check`: it needs a large download, a display, a Vulkan driver and several minutes.

## Consequences

A new Minecraft version can stop the agent compiling. The check does not test the mouse, the key bindings or what the screens look like: a person looks at the screenshots.

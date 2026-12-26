# 0600. The client check drives the real client with a Java agent

Status: superseded by i1801

## Context

Every integration test uses orewyn's own test client, which shares orewyn's packet definitions and does not predict movement, blocks or containers as the game does. A check with the real 26.4.1 client by hand found two bugs that no test saw. Doing that by hand again for each feature does not happen.

The client can be driven by sending keyboard and mouse events to its window, or from inside its process. Window events depend on the window's focus, the mouse grab and the speed of the renderer. The 26.x client is not obfuscated, so code inside it can use its classes by name.

## Decision

`cargo xtask client-check` starts an instance and the real client, and loads `crates/orewyn/java/ClientDriver.java` into the client as a Java agent. The agent changes no class. It presses the client's own key mappings, calls what the container screens call, and reads what the client holds. The task holds the script and the assertions in Rust, and talks to the agent over a local socket, one line for each command.

The client, its libraries and its assets come from Mojang, checked by SHA-1, and stay in `.cache/` (ADR 0012). It draws in software on a virtual display, so it runs in a container. The task needs `--accept-eula`.

The check is run by hand, not by `cargo xtask check`: it downloads more than 200 MB, needs a display and a Vulkan driver, and takes several minutes.

## Consequences

The check sees what the client predicts and what the instance takes back: a position packet after the join that no command asked for is a refused move. A new step is one Rust function and one row in the list of steps.

The agent names classes of the client, so a new Minecraft version can stop it compiling. It does not test the mouse, the keyboard bindings or what the screens look like: a person looks at the screenshots for that.

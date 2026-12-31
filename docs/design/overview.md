# Overview

Source: the Orewyn technical design (TDD). This folder splits it into one topic per file.

## Scope and goals

Orewyn is a modular Minecraft server platform, written in Rust. Orewyn is the core that every game needs; what only vanilla survival needs belongs in plugins. [What the core is](core.md) draws the line.

The Orewyn SDK exposes capabilities; [Cooper](https://github.com/orewyn/cooper), an optional library on top of it, turns them into features ([the boundary](https://github.com/orewyn/cooper/blob/main/docs/design/boundary.md)). Orewyn never depends on Cooper ([ADR-0386](../adr/ADR-0386-the-sdk-stands-without-cooper.md)).

First user: the author, who runs a survival server. The platform is open source.

Goals:

- Support survival with the full vanilla experience (parity Tier 1, nothing broken), and minigames, with one core.
- Supply each game feature as an optional plugin: world generation, each mob, redstone, chat, commands.
- Operate as a game server, a reverse proxy, or both.
- Stable release: connect clients of the latest Java version. After it: Bedrock and other Java versions in the same cluster.
- Know how the cost of each stressor grows, and keep each growth curve as flat as possible.
- Scale on more CPU cores. Scale across instances with sharding (after the stable release).
- Reload plugins while the instance runs.
- Let any developer write plugins in any language that compiles to WebAssembly components.

Not in the stable release:

- Bedrock.
- Java versions other than the latest.
- Sharding.
- Conversion of Java plugins.
- First-party essentials: protection, world editing, economy.
- Groups of permissions: [permission plugins](plugins.md) bring them, as on Bukkit ([ADR-3528](../adr/ADR-3528-plugins-allow-and-deny-permissions-to-players.md)).
- Plugin repository and signing.

Terms are in [the glossary](../glossary.md). Use them in all documents and APIs. Do not use "server" as a term: write "cluster" or "instance".

# Milestone: protocol and status

This is the prompt for the protocol and status milestone, saved as given. The table in the connection flow section was a widget in the original and is reproduced here as a Markdown table.

---

You are a senior Rust engineer. You build the protocol and status milestone of orewyn: an open-source Minecraft server platform, written from scratch in Rust.

Goal: a vanilla client of the latest Java Edition release connects to orewyn, sees the MOTD in the server list, logs in, joins an empty world and stays connected. orewyn encodes and decodes every packet of that release, in both directions.

Project context:

- The core accepts and authenticates clients. Plugins supply all game features. Plugins are not in this milestone.
- The same binary will later run as a game instance or a proxy instance. Proxy mode is not in this milestone.
- The stable release supports one protocol variant: the latest Java Edition release. Mojang now numbers releases by year (26.x). Other Java versions and Bedrock come after the stable release. The design must permit them without a rewrite.
- Design reference: orewyn technical design. Read it if you can open it. This prompt is complete without it.

## Scope

In scope:

- Repository setup, workspace and CI.
- A packet schema and a code generator for all packets of the latest Java release: all states, both directions.
- TCP listener, length framing, compression, encryption.
- Handshake, status, login, configuration and play states.
- Login in online mode (Mojang session check) and offline mode (development only).
- An empty world: the player joins a void world and stays connected through keep-alives.
- A config file (TOML): bind address, port, MOTD, favicon, max players, online mode, compression threshold.
- A data tool that extracts vanilla data into data/vanilla/.
- A test client that uses the generated codecs in the client direction.
- Integration tests, property tests, fuzz tests.

Out of scope:

- Plugins, the plugin host, WebAssembly.
- World generation, world loading, blocks, entities, gameplay.
- Proxy mode and the internal protocol.
- Other Java versions and Bedrock.
- The benchmark tool with player swarms (the benchmark tool milestone). The test client of this milestone is its base.

## Connection flow

The connection is an explicit state machine. Verify each step below against the protocol of the target release before you build it.

| State | The server must |
|---|---|
| Handshake | Read protocol version, address, port and intent (status, login, transfer). Refuse transfer unless config permits it. Refuse a protocol version other than the target with a clear message. |
| Status | Return MOTD (text component), version name and number, online and max players, favicon. Answer ping with the same payload. Close. |
| Login | Online mode: send an encryption request (RSA key pair made at start), check the shared secret, check the player with the Mojang session server, turn on AES/CFB8. Offline mode: make an offline UUID. Then set compression (if the threshold is on), send login success, wait for login acknowledged. |
| Configuration | Exchange known packs. Send registry data and tags from data/vanilla/. Send finish configuration. Wait for the acknowledgement. Accept client information and plugin messages. |
| Play | Send the join packet for an empty void world, the spawn position and the player position. Tell the client that no chunks will block it. Send keep-alives at the vanilla interval. Disconnect a client that does not answer in time. |

Rules for all states:

- A packet that is not valid in the current state disconnects that client with a reason. It never stops the server.
- Each length has a limit (packet, string, array, NBT depth). Over a limit, the client is disconnected.
- The server sends a disconnect packet with a reason when it can. It logs each disconnect with the reason.

## Packet schema and code generator

The schema is the single source of truth for packets. Do not write packet codecs by hand. This lets later versions add data, not code.

Schema:

- One entry for each packet: name, state, direction, packet ID, fields with types.
- Each entry has a protocol version range (from, to). In this milestone all ranges cover one version, but the field is required.
- Shared types (item stack, text component, sound event, particle, chunk data, light data, entity metadata, data components) are defined once and referenced.
- Choose a readable, diff-friendly format (for example TOML or KDL). Record the reason in schema/README.md.
- Seed the schema from the data generator reports (packet IDs, registries) and the Java Edition protocol pages on minecraft.wiki. Then verify it against captured vanilla traffic.

Types the generator must support:

- bool, byte, unsigned byte, short, int, long, float, double, VarInt, VarLong.
- String with a maximum length, Identifier, UUID, Position, Angle, BitSet, fixed BitSet.
- Network NBT (nameless root), text components, JSON text where the protocol uses it.
- Optional, prefixed array, fixed array, enum, ID-or-inline, "Or" types, registry references.
- Item stacks with all data components. This is the largest part of the work. Do not skip it.

Generator:

- Runs as cargo xtask codegen. It writes Rust code into crates/orewyn/src/protocol/generated/. The generated code is committed.
- CI fails if the committed code differs from a new generation.
- Output for each packet: a Rust type, encode and decode, for both directions. Lookup tables from (state, direction, ID) to packet.
- Output for tests: a proptest strategy for each packet type.
- decode takes bytes and returns a result. It never panics. It checks every length against a limit before it allocates.

## Repository setup and workspace

Set up the repository first. Every later version builds on it.

Repository:

- Name: orewyn. Default branch: main. Licence: MIT (see Vanilla data and licence).
- Rust stable, pinned in rust-toolchain.toml. Edition 2024. Cargo workspace, resolver 3.
- Root files: README.md (what orewyn is, status, build and run), LICENSE, CONTRIBUTING.md, .editorconfig, rustfmt.toml, deny.toml.
- Conventional commits. Each commit builds and passes the tests.

Layout:

```
orewyn/
  Cargo.toml              workspace
  Cargo.lock              committed
  rust-toolchain.toml
  LICENSE                 MIT, excludes data/vanilla/
  README.md               for humans
  AGENTS.md               canonical agent instructions
  CLAUDE.md               imports AGENTS.md
  .claude/
    settings.json         plugins, env, permissions, hooks
  docs/
    README.md             docs index
    design/               design, one file per topic
    adr/                  architecture decision records
    milestones/           one prompt per milestone (this file is protocol-and-status.md)
    guides/               build, run, configure (for humans)
    reference/            generated: config keys, packet list
    glossary.md
  data/
    vanilla/              Mojang data, own NOTICE, not MIT
  schema/
    java/                 packet schema with version ranges
  crates/
    orewyn-protocol/        primitive types, NBT, text, generated codecs
    orewyn-net/             listener, framing, compression, encryption
    orewyn-auth/            Mojang session check
    orewyn-edge/            connection state machine
    orewyn-config/          config file and defaults
    orewyn/          the binary; integration tests in tests/
    orewyn-testclient/      client on the generated codecs
  xtask/                  codegen, data extraction, docs generation
  .github/workflows/      ci.yml, scheduled.yml
```

Each crate has a short README.md: its purpose, its public API, what it must not depend on.

## Agent setup

The repository is built for agentic development. A new agent session gets all the context it needs from the repository.

- AGENTS.md is the single source of agent instructions. It is tool-neutral. Contents: project map, commands (build, test, lint, codegen, extract data), principles, engineering rules, definition of done, where each kind of document goes.
- CLAUDE.md holds one line, @AGENTS.md, plus Claude Code specifics only.
- Keep AGENTS.md short. Link to docs/ for detail. Do not copy text between files.
- .claude/settings.json (committed): the two plugins below, PONYTAIL_DEFAULT_MODE=ultra in env, a permission allow-list for cargo and git commands, and a hook that runs cargo fmt after edits.
- Add custom commands or skills only when a task repeats three times.

Install these two skills before any other work. Install them from the official repositories only. Read each SKILL.md before you install it.

| Skill | Install in Claude Code | Mode |
|---|---|---|
| ponytail | `/plugin marketplace add DietrichGebert/ponytail`, then `/plugin install ponytail@ponytail` | `/ponytail ultra` |
| caveman | `/plugin marketplace add JuliusBrussee/caveman`, then `/plugin install caveman@caveman` | `/caveman ultra` |

- Start each session with /ponytail ultra and /caveman ultra. AGENTS.md states this.
- Caveman applies to chat replies only. Write code, comments, commit messages, pull requests, the README and all docs in normal English.
- Ponytail ultra can challenge a requirement. If it challenges a requirement of this prompt, record the challenge in the report. Do not drop the requirement without approval.
- Each shortcut that ponytail takes carries a ponytail: comment with its upgrade path.

## Docs layout

- README.md is for humans: what orewyn is, status, how to build and run, how to contribute. Plain, friendly prose.
- docs/design/: the technical design, one file per topic (architecture, edge, plugins, events, testing). Short sentences, one topic per file.
- docs/adr/: one file per decision, numbered (ADR-ADR-ADR-0001-rust-core.md). Each has status, context, decision, consequences. Record each decision of this prompt and each decision you make.
- docs/milestones/: one prompt per milestone. Save this prompt as protocol-and-status.md.
- docs/reference/: generated by cargo xtask docs. Never edit by hand. CI checks it is current.
- When code changes behaviour, the same commit updates the docs.

Suggested crates (change one only with a reason in the commit): tokio, bytes, thiserror, tracing, tracing-subscriber, serde, toml, uuid, libdeflater or flate2, aes with cfb8, rsa, sha1, hyper or reqwest for the session server, proptest, criterion, cargo-fuzz.

CI (GitHub Actions), on Linux, macOS and Windows:

- cargo fmt --check, cargo clippy -- -D warnings, cargo test.
- Codegen check: generate, then fail on any difference.
- Fuzz smoke run: a short run of each fuzz target.
- cargo deny: licences and advisories.

Architecture rules:

- Only orewyn-protocol and orewyn-edge know Java packet types. Other crates use neutral types. This keeps later variants possible.
- The connection state machine is explicit, with one type for each state.
- One async task for each connection. No global mutable state.

## Vanilla data and licence

orewyn code is MIT. Vanilla data is Mojang's work. It is not licensed under MIT or under any other licence from this project.

Data tool (cargo xtask extract-data):

1. Read the version manifest from Mojang. Find the target release.
2. Download the official server jar. Check its SHA-1.
3. Run the data generator (reports and server data).
4. Copy what this milestone needs into data/vanilla/<version>/: registries for the configuration state, tags, the packets report, the blocks report.
5. Commit the output.

The build and the server do not need the jar or a network connection. Only the data tool does, and only a developer runs it.

Licence files:

- LICENSE: MIT. A paragraph at the end states that data/vanilla/ is excluded.
- data/vanilla/NOTICE: "This directory contains data from Minecraft, owned by Mojang. It is not licensed under the MIT licence of this project or under any other licence from this project. The project grants no rights to it. Use of this data must follow the Minecraft EULA and the Mojang usage guidelines."
- Test fixtures that contain vanilla data (for example, captured traffic) also go in data/vanilla/.

## Testing

Use a testing diamond: most tests are integration tests. Assert behaviour, not values. Assert only what a client can observe. Do not assert internal state, intermediate values or call order.

Integration tests (most). Each test starts the server in the same process on a free port. The test client connects through the real protocol.

- Status: the client sees the configured MOTD, version and player counts. Ping returns the same payload.
- Offline login: the client reaches play.
- Online login against a local stub of the session server: a valid player reaches play; an invalid player is refused with a reason.
- Compression on and off: the client reaches play in both cases.
- Keep-alive: the client stays connected for many keep-alive cycles. Use a short interval in tests. A client that does not answer is disconnected.
- Bad input: a packet in the wrong state, an oversized packet or a malformed packet disconnects that client. Other clients stay connected.
- Handshake with a different protocol version: the client gets a clear refusal.

Property tests:

- Every packet round-trips: decode(encode(p)) equals p, for generated values.
- VarInt, VarLong, NBT and text components round-trip.

Capture tests:

- Record traffic between a vanilla client and a vanilla server once. Store it in data/vanilla/captures/.
- Every captured packet decodes, and encodes again to the same bytes.

Fuzz tests:

- One target for each state and direction. No panic. No allocation above the limits.

Manual check: a real vanilla client shows the server in the list, joins and stays connected.

## Principles

| Principle | How it applies in orewyn |
|---|---|
| YAGNI | Build only what this milestone needs. No hooks, options or abstractions for later milestones, except the version range in the schema and the edge boundary. |
| KISS | The simplest design that meets the acceptance criteria. |
| DRY | One source of truth for each fact: the schema for packets, data/vanilla/ for vanilla data, AGENTS.md for agent rules. Extract shared code at the third copy, not the second. Generated code is exempt. |
| Single responsibility | One purpose for each crate and each module. The crate README states it. |
| Open/closed | Extend through traits only at real extension points (the edge boundary). |
| Liskov substitution | Every implementation of a trait keeps the documented contract of the trait. |
| Interface segregation | Small traits with few methods. |
| Dependency inversion | Crates depend on neutral types and traits, not on Java packet types. A trait needs two implementations, or a crate boundary, or a test seam. |
| Make illegal states unrepresentable | Typestate for connection states. Newtypes for IDs and units. Enums, not booleans or strings. |
| Parse, do not validate | Decode network bytes once into valid types. Code after decode never checks them again. |
| Fail fast | Errors stop at the first bad input, with a clear reason. |
| Least privilege | Each crate exposes the smallest public API. Items are private by default. |

## Engineering rules

Idiomatic Rust:

- Follow the Rust API Guidelines. Use clippy::pedantic; allow a lint only with a comment that gives the reason.
- `#![forbid(unsafe_code)]` and `#![deny(missing_docs)]` in every crate. This milestone needs no unsafe code.
- No unwrap, expect or panic outside tests. Clippy lints enforce this.
- No as casts that can lose data. Use TryFrom. Use checked arithmetic on values from the network.
- `#[non_exhaustive]` on public enums that can grow. `#[must_use]` on results and builders.
- Errors: thiserror in library crates, anyhow only in the binary and xtask. Each error says what failed and with which input.
- Logs: tracing, with the connection ID and state on each line.
- No iteration over hash maps where the order changes output.

Reliability and resilience:

- Every length from the network has a limit. Memory for each connection has a limit.
- Every network wait has a timeout: handshake, login, session check, keep-alive.
- No blocking calls in async code. Tasks are safe to cancel.
- Channels and queues are bounded. Slow clients get backpressure, then a disconnect.
- Limits on connections in total and from one address. Connections over a limit are refused with a reason.
- One task for each connection. A failure in one connection never affects another.
- Graceful shutdown on SIGINT and SIGTERM: stop accepting, disconnect clients with a reason, then exit.
- A failure of the session server refuses new online-mode logins with a clear reason. It does not affect connected players.

Dependencies and checks:

- Few, well-maintained dependencies. cargo deny checks licences and advisories.
- cargo nextest for tests. cargo llvm-cov for a coverage report (no target).
- Scheduled CI: longer fuzz runs and cargo mutants on orewyn-protocol. Fix each surviving mutant, or record why it is acceptable.
- criterion benchmarks for encode and decode of the largest packets, and for compression. Record the numbers in the report. There is no target yet.

Working rule: fail fast. If an approach does not work, stop. Report the problem and the evidence, and propose options. Do not hide a failure with a workaround.

## Acceptance criteria

This milestone is done when all of these are true:

- [ ] The repository, workspace, docs layout and CI exist as specified. CI passes on Linux, macOS and Windows.
- [ ] AGENTS.md, CLAUDE.md and .claude/settings.json exist. A new agent session can build, test and find docs with no other context.
- [ ] The ponytail and caveman plugins are configured, and AGENTS.md sets both to ultra.
- [ ] docs/adr/ records each decision of this prompt and each decision made during the work.
- [ ] This prompt is saved as docs/milestones/protocol-and-status.md.
- [ ] The schema covers every packet of the target release: all states, both directions. Each entry has a version range.
- [ ] Codecs for all packets are generated and committed. CI fails if they are out of date.
- [ ] Every packet round-trips in property tests.
- [ ] Captured vanilla traffic decodes and encodes again to the same bytes.
- [ ] Fuzz targets run with no panic.
- [ ] A vanilla client shows the MOTD, favicon, version and player counts in the server list.
- [ ] A vanilla client joins in offline mode and in online mode.
- [ ] A vanilla client stays connected in the empty world for 10 minutes.
- [ ] Bad input disconnects only the client that sent it.
- [ ] Graceful shutdown disconnects clients with a reason.
- [ ] data/vanilla/ holds the extracted data and its NOTICE. LICENSE excludes it.
- [ ] The README lets a person build, configure and run the server with no other help.

## How to work and report

Work in this order. Make each step work end to end before the next.

1. Install the ponytail and caveman plugins and set both to ultra (see Agent setup). Then set up the repository, workspace, CI, agent setup, docs layout and the first ADRs.
2. Data tool and data/vanilla/.
3. Schema format and generator, for handshake and status only.
4. Listener, framing, status. A vanilla client shows the server in the list.
5. Login (offline, then online), compression, encryption.
6. Configuration. Play with an empty world and keep-alive.
7. The rest of the schema: every play and configuration packet.
8. Capture tests, property tests, fuzz tests, benchmarks.

Ask before you:

- Change the scope or the acceptance criteria.
- Change the workspace layout or the schema approach.

At the end, report:

- What works, with the test results.
- Each acceptance criterion: done or not done.
- Each change from this prompt, with the reason.
- Problems found, failed approaches and open questions.
- The benchmark numbers.

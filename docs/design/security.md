# Security standards

orewyn is secure by default: a fresh instance with the generated config is safe to put on the open internet, and every weaker setting is a choice that the admin makes. At start the instance logs a warning for `online-mode = false`, for RCON or management without encryption off loopback, and for player addresses in the logs. This file holds the threat model, the rules that follow from it, the check behind each rule, and what later milestones must keep. The decisions are in [ADR-0116](../adr/ADR-0116-security-standards-and-their-guard-rails.md). How to report a flaw is in [SECURITY.md](../../SECURITY.md).

As in the [coding standards](coding-standards.md), each rule names its guardrail: **lint**, **check** (a step of `cargo xtask check`), **test**, or **review** when a person or an agent applies it by hand until a check exists. Prefer the type system, then a lint, then a check, then a test, and only then prose.

## Threat model

Each row says what the model requires and what checks it. A check named `x.rs` without a folder is in `crates/orewyn/tests/it`. **review** means that no test covers it.

| Who | What they control | What they must not reach | Checked by |
|---|---|---|---|
| A network client before login | Any bytes on TCP 25565, from many addresses | An address of its choosing; memory, CPU or a queue place that grows with what it sends; another player's connection; the session service's patience | [Bytes from outside](#bytes-from-outside), [Resources](#resources-and-denial-of-service): `hostile.rs`, `proxy_protocol.rs`, fuzz targets |
| A logged-in player | Every play packet, at any rate, with any value | Another player's state or connection; the kernel's queues; a panic; a position, item or permission the rules do not give | `hostile.rs`, `chat.rs`, `movement_range.rs`, `movement_budget.rs` |
| A plugin (WebAssembly) | Its own code and memory; the lines, SQL, requests and names it hands to host imports | Host memory, files, sockets, clocks, threads; a host import its manifest does not request and the admin did not approve; more time or memory than its limits | [Plugins](#plugins): `orewyn::plugin::host`, `host/database_files.rs`, `kernel/hostile.rs` |
| A world or data file | Every byte of a region file, `level.dat`, a `.mcc` file, a schematic, a replay, a plugin package | A panic, memory without a bound, a path outside its folder | Fuzz targets, `storage/anvil/link_tests.rs`, `storage/whole/tests.rs` |
| The session service and its network | Answers to the discovery, verify and profile requests | A login without a verified profile; memory without a bound; a downgrade from TLS | `net/auth_session.rs` |
| Anyone who reaches `cluster.listen` | Bytes before and during TLS | A link without a certificate of the cluster | `cluster/certs.rs` |
| A proxy (its key) | Who each player of its links is, and their client data and actions on each game instance that it dials | A token used twice, altered, expired or signed for another instance | `cluster/identity.rs`, `orewyn::net::link` |
| A game instance (its key) | What the clients of its players get, moves of them to other instances, and, with a service instance, shared player data, lists, chat and cluster calls | Signing a player's identity; a call of a `host:` or `orewyn:` contract on another instance | `cluster/identity.rs`, `cluster/switch.rs`; calls: review |
| A service instance (its key) | The shared player data, operators and bans of each game instance that names it | Anything on a game instance beyond what it serves | review |
| An external server | What it sends its players; with forwarding, the shared secret | Other players' connections; the proxy's memory | [External instances](#external-instances): `cluster/external.rs`, `cluster/switch_external.rs` |
| An HTTP client, when `http.enabled` | Any bytes on the HTTP listener; a web page that reaches localhost through the user's browser | Memory beyond the limits; a plugin that did not ask to serve; a socket in a plugin | `plugins/http.rs` |
| A Query client, when `query.enabled` | Any UDP datagrams, with a forged source address | Memory that grows with them; a stat without a token sent to that address; the plugin list; a tick | `query.rs`, fuzz target `query_datagram` |
| An RCON client, when `rcon.enabled` | Bytes before the password; after it, every command at level 4 | A command without the password; unlimited guesses | `rcon_places.rs`, `rcon_lockout.rs`; the constant-time compare: review |
| A management client, when `management.enabled` | A WebSocket handshake and JSON-RPC; with the secret, the lists, operators, settings, rules, save and stop | Anything without the secret; a browser from an origin that is not allowed; a message over its limit | `management.rs`, `management_access.rs` |
| A metrics reader, when `metrics.enabled` | HTTP requests, with no password | Anything but the metrics; a rebound web page on loopback | `metrics.rs` |
| An operator, the console | Commands at their level; the console and standard input have level 4 | A command above their level | `commands.rs`, `admin_commands.rs`; the console is the instance's operating system user, who is trusted |
| The database server and its network | Every answer to a plugin's statement | An answer beyond its budget in the host | [Plugins](#plugins): `host/database_limits.rs`; the server's own rights and TLS are the admin's |
| A telemetry collector, when `otlp.*` | Its answers, and everything sent to it | A secret or a player address in a log or span; a stalled instance | `metrics/traces.rs`, `metrics/otlp.rs` |
| A reader of a shared crash report | Nothing; reads the report and its replay | Secrets and player addresses | `crash.rs` |
| The supply chain | A crate, a toolchain, a downloaded jar | A dependency with a known advisory, an unknown registry or a wrong checksum | [Dependencies](#dependencies): `cargo deny` |

Trusted: the admin, the config file, the operating system user of the instance, and a native plugin that the admin compiled in ([operations](operations.md#security)). A certificate of the cluster is trusted until it expires: there is no allow list and no revocation ([clusters](../guides/clusters.md)).

### Known gaps

The code does not meet the model in these places yet. The change that closes one removes its line.

- The MySQL and PostgreSQL drivers receive a whole row, whatever its size, before the host sees it ([#1964](https://github.com/orewyn/orewyn/issues/1964)).

## Rules

### Bytes from outside

- **type, check**: a packet is decoded once into valid types by generated code; nobody writes a codec by hand ([ADR-0003](../adr/ADR-0003-schema-is-source-of-truth.md)). Every string, byte array and list type of the schema carries its limit (`string(N)`, `bytes(N)`, `rest(N)`, `array(T, N)`), so a field without a limit cannot be written.
- **test**: a frame's length is a claim too. Before play, a frame may be as long as the longest packet of its state and no longer: 8 KiB in handshake, status and login, 64 KiB in configuration. A longer frame is refused by its length prefix.
- **test**: a count that a peer sends is a claim. A decoder reserves room for at most 1,024 items before it has read them (`orewyn::wire::codec::reserve_for`) and grows the list as items arrive.
- **lint** (`clippy::indexing_slicing`, denied in `orewyn::protocol`, `orewyn::net`, `orewyn::edge`, `orewyn::net::auth`, `orewyn::config` and `orewyn::plugin::host`; `clippy::string_slice` in `orewyn::protocol`, `orewyn::net`, `orewyn::edge` and `orewyn::config`): code that reads outside bytes, or answers a plugin, cannot panic on an index. A new crate that parses bytes from the network or a file denies both lints in its `lib.rs`.
- **test**: a plugin chooses the signature of its imports, so a host function never indexes its result slice, and an import that does not return the one `result` of its contract is refused when the plugin loads.
- **lint** (the panic lints of the coding standards): no `unwrap`, `expect` or `panic` outside tests.
- **test**: every reader of outside bytes has a fuzz target in `test/fuzz/fuzz_targets` and a property test that it never panics. A new reader adds its target in the same commit.
- **test** (`wire/nbt/read/tests.rs`, fuzz target `stored_nbt`, [ADR-0527](../adr/ADR-0527-stored-nbt-has-a-memory-budget.md)): one NBT value from a file takes at most 100 MiB of decoded memory, counted as for the network, so a small world or data file cannot fill the memory. **test** (`storage/anvil/template/tests.rs`): a structure file that decompresses to over 8 MiB is refused.
- **test** (`storage/anvil/template/tests.rs`, [ADR-0625](../adr/ADR-0625-structure-blocks-share-their-state.md)): what a file states once and uses many times is shared, never copied for each use, so a small file cannot expand past its budgets. The blocks of a structure share the name and the properties of their palette entry.
- **test** (`storage/anvil/size_tests.rs`, `storage/whole/tests.rs`): a file of a world that is read whole is opened with a size limit and refused over it: 64 MiB for a gzip NBT file (`level.dat`, player data, `data/*.dat`, a structure), 16 MiB for a JSON file (advancements, statistics, the old clock file, a backup manifest) and 1 GiB for a Slime or Polar world, which is not written over that either ([ADR-0530](../adr/ADR-0530-size-limits-for-whole-files.md)).
- **test** (`storage/anvil/convert/extras.rs`, `storage/slime/chunk_tests.rs`): the names of a compound from a file are looked up in an index, never one by one along its entries, so about a million of them cannot hang a chunk load (CWE-400).
- **test** (`instance/functions.rs`): a data pack file that fails to read counts against the total of all packs as much as it may have been inflated (CWE-409).
- **test** (`storage/upgrade/tests.rs`): stored data that is upgraded has the budget of stored NBT, not that of the network.
- **review**: decompression has a limit on the output, checked while reading, not after. A file is opened with a size limit when its size comes from outside (`orewyn::storage::anvil` reads a `.mcc` file only up to the chunk limit).
- **review**: a number from outside is finite and in range before it reaches the kernel. Use checked arithmetic on outside values.
- **test** (`crates/orewyn/tests/it/movement_range.rs`, [ADR-0534](../adr/ADR-0534-refuse-a-position-outside-the-world.md)): `Acted::new` drops a position of a player or a vehicle that is not finite or is outside vanilla's range (3.0E7 blocks across, 2.0E7 up and down), also in a world without a physics provider.

### Resources and denial of service

- **test** (`crates/orewyn/tests/it/plugins/command_owner.rs`, [ADR-0638](../adr/ADR-0638-command-answers-over-a-share-wait.md)): a plugin gets at most 64 answers of `host:commands/run` in a tick, each in a call with its own deadline; the rest wait. No line of a plugin runs while 65,536 of its answers wait.
- **test** (`instance/game_tests_tests.rs`): a test environment takes at most 256 environments in all, 8 deep.
- **test** (`crates/orewyn/tests/it/drops.rs`): a spectator moves, throws and crafts nothing by a click in a screen.
- **test** (`crates/orewyn/tests/it/drops.rs`, `crafter.rs`, `beacons.rs`, `displays/lecterns.rs`, `mobs/trading.rs`): nor by the key that swaps the hands, or through a screen that stayed open from before: no button (lectern, enchanting, stonecutter, loom), trade, beacon power or crafter slot.
- **test** (`crates/orewyn/tests/it/plugins/command_owner.rs`, [ADR-0640](../adr/ADR-0640-plugin-commands-of-lines-have-a-share.md)): the lines of a plugin run at most 64 plugin commands in a tick, each in a call with its own deadline; one over that does not run.
- **lint** (`disallowed-methods`: `tokio::sync::mpsc::unbounded_channel`): every queue has a bound. A full queue drops, refuses or disconnects; it never waits without a timeout.
- **review** ([ADR-0582](../adr/ADR-0582-actions-apply-when-they-arrive.md)): client actions are applied between ticks, so a flood runs as it arrives. A batch is at most 256 actions from a queue with a bound, none starts in the last 5 ms before a tick, and the packet budget of each client stays. The batch takes actions in queue order, so one player's flood delays the others by no more than it did at the start of a tick.
- **review**: memory and work that a peer causes are bounded for each connection, and a limit that one peer reaches never costs another peer. A queue that all players share has a limit for each player in front of it.
- **test** (`crates/orewyn/tests/it/plugins/clients.rs`, [ADR-0608](../adr/ADR-0608-registered-channels-are-bounded.md)): of the channels that a client registers, the instance keeps at most 128 valid identifiers of at most 128 bytes, and its copies of a client's information share them.
- **test** (`crates/orewyn/tests/it/plugins/command_values.rs`, [ADR-0630](../adr/ADR-0630-the-answer-to-resolved-words-is-bounded.md)): a host import that builds an answer from a short request bounds the answer while it collects it, not only the request. `host:commands/run.resolve` takes at most 128 words, which match at most 65,536 entities and players together.
- **test** (`crates/orewyn/tests/it/hostile.rs`): a client in play has a packet budget (`max-packets-per-second`, a burst of 7 seconds). Over it, the client is disconnected with `disconnect.spam`.
- **test** (`crates/orewyn/tests/it/chat.rs`, [ADR-0532](../adr/ADR-0532-throttle-command-suggestions.md)): a request to complete a command line is checked for illegal characters and throttled as chat is, with numbers that fit typing. **test** (`kernel/commands/specs.rs`): the command table of a level is built once, not for each request.
- **test**: every wait on a peer has a timeout, and the way from connect to play has one total deadline (`pre-play-timeout-ms`), so a slow or silent client cannot hold a connection or a player's place. The exceptions are the times to accept the code of conduct and to load the resource pack, which have their own limits (`join.code-of-conduct-timeout-ms`, [ADR-0335](../adr/ADR-0335-server-links-and-code-of-conduct.md); `join.resource-pack.timeout-ms`, [ADR-0305](../adr/ADR-0305-the-resource-pack-of-an-instance.md)).
- **test** (`crates/orewyn/tests/it/login.rs`, `proxy_protocol.rs`, [ADR-0607](../adr/ADR-0607-close-a-connection-over-the-limits-at-accept.md)): the game port holds at most `max-connections` connections plus 16 that are told why they are refused. One over the total is closed at accept. One over `max-connections-per-address` (an IPv6 `/64` is one address) takes no place of the total.
- **test**: logins are limited over time for each address (`max-logins-per-address-per-minute`; an IPv6 `/64` is one address): a login over the limit is refused before the key exchange and the session check. At most 16,384 addresses are tracked; while the table is full, the others share the budget of one (**test** `edge/throttle.rs`, [ADR-0619](../adr/ADR-0619-peers-cannot-fill-the-log-or-the-login-table.md)). A player has one connection: a second login ends the first with `multiplayer.disconnect.duplicate_login`.
- **test** (`crates/orewyn/tests/it/metrics.rs`): the metrics endpoint answers at most 16 connections at once, at most 4 of them from one address (an IPv6 `/64` is one address, [ADR-0406](../adr/ADR-0406-one-address-has-a-share-of-the-metrics-places.md)). A connection over either limit is closed, and a request and its answer have 5 seconds together.
- **test** (`crates/orewyn/tests/it/metrics.rs`): on a loopback address, the metrics endpoint answers 403 to a request whose `Host` names another machine, or whose headers do not end within 8 KiB, so a web page cannot read it by DNS rebinding.
- **review**: a caller cannot switch traces on. The `traceparent` of a request to the HTTP listener of the plugins gives the trace ID, not the decision to export it ([ADR-0543](../adr/ADR-0543-traces-of-operations-and-slow-ticks.md)).
- **test** (`crates/orewyn/tests/it/metrics/otlp.rs`): a collector that is away or slow costs its data only: a push has a time limit of 10 seconds, the next one waits for it, and a stop waits at most 5 seconds.
- **test** (`crates/orewyn/tests/it/proxy_protocol.rs`, [ADR-0337](../adr/ADR-0337-proxy-protocol-from-trusted-addresses.md)): a client chooses no address. The PROXY protocol header is off by default; when `proxy-protocol-trusted` names balancers, only they may connect, and each connection starts with a header. The header is at most 2 KiB after its fixed part, must arrive within `login-timeout-ms` in the connection's own task, and takes a place of `max-connections` while it does (fuzz target `proxy_protocol`). A refusal is logged at `debug`.
- **test** (`crates/orewyn/tests/it/watchdog.rs`): a tick that hangs past `max-tick-time-ms` (on by default) or a panic of the kernel thread ends the process, so that it does not hold players in a world that stands still ([ADR-0330](../adr/ADR-0330-end-a-process-that-no-longer-ticks.md)). Work that a peer can make one tick do stays bounded: the watchdog is no limit on it.
- **test** (`crates/orewyn/tests/it/movement_budget.rs`, [ADR-0533](../adr/ADR-0533-a-budget-for-the-collision-work-of-moves.md)): the blocks that the collision check reads for one player in one tick have a budget, whatever the number of move packets. A move over it is refused and the player held.
- **review**: a log line that a peer can cause without limit is `debug` or lower, or has a rate limit. **test** (`crates/orewyn/tests/it/hostile/log_flood.rs`, [ADR-0619](../adr/ADR-0619-peers-cannot-fill-the-log-or-the-login-table.md)): a connection that fails before login is `debug`, and a full status or login queue is told once in 10 seconds.
- **test** (`crates/orewyn/tests/it/action_share.rs`, [ADR-0306](../adr/ADR-0306-limits-the-review-left-open.md)): at most 1,024 actions of one player wait in the action queue. What is over it is dropped, so one player's flood costs no other player an action.
- **test** (`crates/orewyn/tests/it/action_share.rs`): what clients say of themselves in play shares a queue with joins and leaves. At most 64 such changes of one player wait in it, and those of all players take at most half of it, so a flood drops changes and no leave ([ADR-0621](../adr/ADR-0621-client-changes-have-a-share-of-the-presence-queue.md)).
- **test** (`wire/nbt/read/tests.rs`): one NBT value from the network takes at most 2 MiB of decoded memory, counted as vanilla does.
- **review**: a limit must not move a growth curve (`cargo xtask bench --gate`, by hand).

### Identity and encryption

- **test**: online mode is the default. The login is the 26.4 key exchange ([ADR-0017](../adr/ADR-0017-login-key-exchange.md)): a fresh X25519 key pair for each login from the operating system's randomness, a refused weak key, the integrity digest compared in constant time, then the session check, then AES/CFB8 with a key for each direction.
- **test**: the session service is reached over TLS. `services-discovery-url` must be `https`; `http` is accepted only for a loopback address, and a discovery document read over `https` cannot name an `http` endpoint. No redirect is followed. A discovery answer that lacks the endpoint or names one that is not `https` is not kept. An answer is read up to 256 KiB.
- **test**: a session service failure refuses the login. No path lets a player in without a verified profile while online mode is on.
- **review**: secrets (keys, shared secrets, passwords, tokens) never reach a log, an error message, a replay, a crash report or a `Debug` output. A type that holds key material writes its own `Debug`. Compare secrets in constant time.
- **test** (`net/auth_session.rs`, `config/secure_defaults.rs`, `log_files.rs` in `crates/orewyn/tests/it`): an error of the session or profile service holds no URL, which names the player and the server ID and can hold a credential. The forwarding secret and a database URL other than a `sqlite:` path are given to the redaction module, and the database settings leave the URL out of `Debug`. A custom `services-discovery-url` is a `secret::Secret`, so `Debug` of the config file, of the settings and of the session client shows none of it (CWE-532).
- **test** (`crates/orewyn/tests/it/log_files.rs`, [ADR-0331](../adr/ADR-0331-log-files-that-rotate.md)): every line of standard output and of the log files goes through the one redaction module; player addresses are shown only with `log.player-addresses = true`, which the instance logs as a warning at start.
- **test** (`instance/logging/file.rs`): the log files take a bounded disk, `log.max-size-kib` times `log.max-files` plus the current one, so a peer that causes lines cannot fill it. Only files with the name of a rotated log are deleted.
- **test** (`crates/orewyn/tests/it/config/parse_errors.rs`, [ADR-0626](../adr/ADR-0626-a-parse-error-never-quotes-the-line.md)): a config or a plugin's `config.toml` that does not parse is told by line, column and reason. The line is never quoted and no value of it is repeated (CWE-209, CWE-532).
- **review**: randomness for keys, salts, nonces and IDs comes from `getrandom`. A seeded generator is for game logic only.
- **review**: operator rights follow the verified UUID, never the name.
- **test** (`crates/orewyn/tests/it/forwarding.rs`): an instance does not start with a forwarding secret of fewer than 12 bytes, and a proxy that signs with one does not start either ([ADR-0482](../adr/ADR-0482-a-forwarding-secret-has-at-least-12-bytes.md)).

### Plugins

- **test** (`crates/orewyn/tests/it/host/database_files.rs`, `plugin/host/db/guard.rs`): a plugin's SQL on SQLite opens, creates and writes no other file; `ATTACH`, `DETACH`, `VACUUM`, `PRAGMA` and `load_extension` are refused before they run ([ADR-0524](../adr/ADR-0524-plugin-sql-names-no-file.md)). **review**: on MySQL and PostgreSQL the rights of the database user are the limit ([database guide](../guides/database.md#rights-of-the-database-user)).
- **test** (`plugin/host/db/plugins.rs`, `crates/orewyn/tests/it/host/database_tls.rs`, [ADR-0624](../adr/ADR-0624-only-the-config-sets-a-schema.md)): a manifest cannot choose a schema, which on SQLite is another file; only the config does. A MySQL or PostgreSQL URL of another machine whose TLS mode does not verify the server logs a warning (CWE-295). The connection is still made. **review**: a prefix or a suffix is not a boundary: approved SQL reads and writes every table of its database.
- **test** (`crates/orewyn/tests/it/host/database_limits.rs`, [ADR-0525](../adr/ADR-0525-sqlite-values-are-bounded-when-it-is-compiled.md)): SQLite builds no text, bytes or stored row over 4 MiB, a row over the budget of an answer is refused before the host copies it, and a statement that returns no row is interrupted at its timeout. A SQLite row has at most 64 columns, so it costs at most 256 MiB twice ([ADR-0643](../adr/ADR-0643-sqlite-rows-have-at-most-64-columns.md)). On PostgreSQL `statement_timeout` ends a statement, and on MySQL and MariaDB the host kills the connection ([ADR-0644](../adr/ADR-0644-the-host-kills-abandoned-mysql-connections.md)); these run when `OREWYN_TEST_POSTGRES` and `OREWYN_TEST_MYSQL` are set.
- **test**: a plugin gets only the host imports that its manifest requests and the admin approved; the host defines no import by name, and never links WASI: no files, sockets, clocks, randomness or threads ([plugins](plugins.md)).
- **test** (`orewyn::plugin::host`, `linker/tests.rs`): a permission reaches only the functions of its own contract. A component declares the function names of each import itself, so an import of a host contract with a function that the contract lacks does not load, and the host refuses such a call too.
- **test** (`plugins/limits.rs`, `crates/orewyn/tests/it/kernel/hostile.rs`): each copy has a memory limit, a soft and a hard deadline and a state size limit; a copy that traps is restarted and, after `traps-before-disable`, disabled. A plugin that a world uses is not disabled: its failed work waits longer each time, up to 1 minute, so it cannot spin ([ADR-0592](../adr/ADR-0592-a-critical-plugin-is-never-stopped.md)).
- **test** (`orewyn::plugin::host`, `limits/tests.rs`, [ADR-0526](../adr/ADR-0526-a-memory-limit-holds-for-the-whole-copy.md)): the memory limit holds for all memories of a copy together; what one call makes the host copy out of the plugin costs at most that limit, and is counted before it is reserved; one component has at most 8 core instances, 2 memories and 4 tables, and the pool has that share for every copy (CWE-770).
- **test** (`orewyn::test`, `images.rs`): work that a plugin starts beside the tick is bounded in size and in number: a picture is at most 1024 pixels a side and 256 blocks deep, and a plugin has at most 2 open ([ADR-0234](../adr/ADR-0234-plugins-render-pictures-beside-the-tick.md)).
- **review**: a new host import states its permission in `HOST_CONTRACTS`, bounds every size it takes from the plugin (text, lists, payloads), and says whether a decide handler may call it.
- **test** (`orewyn::vanilla`, `tests/loot/book.rs`): a loot table from a plugin is parsed as strictly as vanilla's, and its size, the plugin's number of edits, and the rolls and items of one roll have a limit ([ADR-0246](../adr/ADR-0246-plugins-edit-loot-tables-through-keyed-edits.md)).
- **test** (`orewyn::instance::item_data`, `edits/tests.rs`): a recipe from a plugin names only known items and plain tags, its JSON, its experience and the plugin's number of edits have a limit, and matching a grid to it is polynomial ([ADR-0344](../adr/ADR-0344-plugins-edit-recipes.md)).
- **test** (`plugins/advancements.rs`): an advancement from a plugin is refused unless its icon, texts and names are ones a client surely reads (also `instance/advancements/checks.rs`), and cannot replace vanilla's. Its JSON and each plugin's number of advancements have a limit ([ADR-0392](../adr/ADR-0392-plugins-add-advancements.md)).
- **review**: text from a plugin that reaches a client goes through the same limits as text from the instance.
- **test** (`commands_typed.rs`, `model/command/tree.rs`): the command tree flags as `restricted` every node that a sender of operator level 0 may not use, so a client shows an operator the whole command and asks before a click runs it, whether a plugin, a book or a world wrote the click ([ADR-0439](../adr/ADR-0439-the-client-asks-before-a-click-runs-an-operator-command.md)). A click that runs a command every player may run is not asked about. The question is the client's: a changed client risks only its own player's rights.
- **test** (`plugins/data.rs`, `world/plugin_data.rs`): a value that a plugin stores on a chunk or block is NBT with a key in a namespace, changes only through its plugin unless shared, and has a limit for each owner, chunk and tick ([ADR-0424](../adr/ADR-0424-data-that-plugins-store.md)).
- **test** (`saved_entities.rs`): a stored entity is run only with a finite position in its chunk and, for one of a plugin, only while that plugin runs with the same component versions; the rest is written back as it was. **review** ([ADR-0448](../adr/ADR-0448-entities-are-saved-with-their-chunk.md)): the entity files are read by the lossless decoder within the region file limits.
- **test** (`plugin/host/host_entities/mob.rs`): a mob with a body that a plugin spawns is of a living type, with a finite health above 0 and at most 1024 and a loot table name of at most 256 bytes; it counts against the plugin's entities ([ADR-0560](../adr/ADR-0560-mob-bodies.md)).
- **test** (`crates/orewyn/tests/it/kernel/forged_events.rs`): a plugin raises only the events that it defines, with a payload of at most 64 KiB, so a subscriber knows who an event is from. The kernel drops any other raise, on every path: a system, an apply, a react and a command.
- **test** (`plugin/manifest/check/names.rs`, [ADR-0641](../adr/ADR-0641-permission-names-are-visible-ascii.md)): a manifest with a permission or cluster service name that is not visible ASCII does not load, and the refusal escapes the name, so it cannot add a line to an error or send an escape sequence to a terminal (CWE-117, CWE-150).
- **test** (`plugin/visible/tests.rs`, `plugin/host/reload/schema/tests.rs`, [ADR-0645](../adr/ADR-0645-refusals-escape-manifest-strings.md)): a refusal of a manifest, a command, a plugin graph, an event conflict or a reload escapes every character of a manifest's string that is not visible ASCII or a space (CWE-117, CWE-150). A manifest that is not valid TOML is told by line, column and reason, without its line.
- **test** (`plugin/commands.rs`): a plugin cannot set the level of another plugin's named permission. A start or a reload with a name in two manifests is refused, generated command names included ([ADR-0609](../adr/ADR-0609-one-plugin-declares-a-named-permission.md)).
- **test** (`plugin/graph.rs`): a plugin cannot take over the event of another installed plugin, also one that is off. A start or a reload with an event that two installed plugins define is refused ([ADR-0632](../adr/ADR-0632-an-installed-plugin-keeps-its-events.md)).
- **test** (`plugins/command_owner.rs`): only the plugin of a command of standard input or RCON that waits adds to its answer, sets its result and runs lines with its RCON mark. The numbers of these commands can be guessed, so each use checks the owner.
- A native plugin is not in the sandbox. It runs only when the admin compiles it in or approves it.
- **test** (`plugin/logs/tests.rs`, [ADR-0306](../adr/ADR-0306-limits-the-review-left-open.md)): the message of a log line of a plugin is cut at 4 KiB, and a plugin writes at most 1,000 lines of each level in 10 seconds.
- **test** (`plugins/log_text.rs`, `kernel/log_text.rs` in `crates/orewyn/tests/it`, [ADR-0636](../adr/ADR-0636-limit-plugin-text-in-instance-lines.md)): a plugin's text in a line of the instance is cut at 4 KiB. The instance writes at most 100 lines with the error of one plugin and 1,000 lines with what its commands say in 10 seconds. What a player, the console and RCON hear is not cut.
- **test** (`kernel/log_text.rs` in `crates/orewyn/tests/it`, [ADR-0639](../adr/ADR-0639-limit-the-plugin-strings-that-instance-lines-repeat.md)): a name, ID, path or command line of a plugin that a line of the instance repeats is cut at 4 KiB. Refusals and failures have 100 lines per plugin in 10 seconds; loaded worlds and chat lines that a plugin wrote share the 1,000 lines of its command text.
- **test** (`plugin/host/cache/tests.rs`, [ADR-0306](../adr/ADR-0306-limits-the-review-left-open.md)): the plugin cache holds machine code that the instance runs. The directory is made for its owner alone, and one that its group or everyone can write to is not used (Unix; on Windows it has the rights of the directory above it).

### The HTTP listener

- **test** (`crates/orewyn/tests/it/plugins/http.rs`): a request reaches only the plugin whose prefix it has; on a loopback address a `Host` of another machine is refused.
- **test** (`crates/orewyn/tests/it/plugins/http.rs`, [ADR-0407](../adr/ADR-0407-one-address-has-a-share-of-the-http-places.md)): one address (an IPv6 `/64` is one address) holds at most `http.max-connections-per-address` connections, 16 by default. A connection over it is closed.
- **review**: at most 64 connections, 32 open requests for each plugin, 16 KiB of headers, 1 MiB of request body, 8 MiB of response body; the headers, the body and the response each have a timeout.
- **review**: the listener checks no password. The plugin checks `Authorization` and `Origin`; a recording redacts the secret headers ([ADR-0232](../adr/ADR-0232-plugins-serve-http-through-the-instance.md)).
- **test** (`crates/orewyn/tests/it/crash.rs`, [ADR-0623](../adr/ADR-0623-a-crash-replay-drops-http-data.md)): the replay of a crash report keeps of an HTTP request the method, the plugin prefix of the path and the values of `accept`, `content-length`, `content-type`, `host` and `user-agent`. The rest of the path, the query, the body and every other header value are removed.

### The Query listener

- **test** (`orewyn::net`, `query`): a datagram is read by one parser with a property test and the fuzz target `query_datagram`; a short or unknown one gets no answer. At most 1,460 bytes of it are read.
- **test**: a stat goes only to the address and port that hold a token at most 30 seconds old. Tokens are a keyed hash and are not stored, so requests take no memory. The handshake answer is under 20 bytes.
- **test**: one address (an IPv6 `/64`) is read 20 times a second, counted in a fixed table ([ADR-0254](../adr/ADR-0254-the-query-listener.md)).
- **review**: no wait is on a peer: an answer that the socket cannot take at once is dropped. A request costs no tick, and the full stat is made at most every 5 seconds. A datagram is logged only at `debug`, and only when the socket fails.
- **review**: anyone who reaches the port learns the names of the players online, so it is off and on loopback by default.

### RCON

- **test** (`crates/orewyn/tests/it/rcon_places.rs`): a client has 10 seconds to take an answer, so one that stops reading is closed and gives its place back.
- **review**: a stop of the instance ends a write that waits.
- **test** (`crates/orewyn/tests/it/rcon_places.rs`): at most 16 connections, at most 4 of them from one address before the password (an IPv6 `/64` is one address, [ADR-0405](../adr/ADR-0405-one-address-has-a-share-of-the-rcon-places.md)). A login that ends gives its pending place back.
- **test** (`secure_defaults.rs`): off and on loopback by default. RCON has no encryption, so a start with it on another address logs a warning that names `rcon.bind`.
- **test** (`orewyn::instance`, `guard`; `rcon_lockout.rs`): five wrong passwords refuse an address (an IPv6 `/64` counts as one) for five minutes. Loopback, which is one count, is never refused: further wrong passwords are answered after 1, 2, 4 and then 8 seconds, with their places held, and the right one is answered at once. A right password clears the count, and a full table forgets the address with the fewest failures first ([ADR-0536](../adr/ADR-0536-loopback-is-never-locked-out.md)).

### The management protocol

The listener of [ADR-0253](../adr/ADR-0253-the-management-protocol.md) answers the [six questions](#before-you-merge-a-change):

- **test** (`crates/orewyn/tests/it/management.rs`, `management_access.rs`): the largest input is a message of 64 KiB, refused by its frame length before it is read, and a batch holds at most 64 requests. The secret has 40 letters and digits and is compared in constant time; five wrong ones refuse the address (an IPv6 `/64` counts as one) for five minutes. Loopback is never refused and not slowed, as the secret cannot be guessed ([ADR-0536](../adr/ADR-0536-loopback-is-never-locked-out.md)).
- **test** (`management_access.rs`, `management.rs`): at most 16 clients, each with a queue of 4 answers, and 64 connections that have not shown the secret yet, which take no place of a client, at most 8 of them from one address (an IPv6 `/64` is one address, [ADR-0349](../adr/ADR-0349-one-address-has-a-share-of-the-pending-places.md)). A client handles one message at a time, so it pays for its own requests; a client that does not read is disconnected and never slows a tick.
- **review**: the TLS and WebSocket handshake ends after 10 seconds and a write after 10 seconds. A client is pinged every 30 seconds and dropped after 90 seconds without a frame.
- **test** (`orewyn::net::jsonrpc`, fuzz target `management_message`): no message makes the reader panic.
- **test** (`secure_defaults.rs`, `management_access.rs`): off, on loopback, with TLS, and no start without a secret. A start with `management.tls = false` on another address logs a warning that names both keys.
- **review**: the secret is redacted from logs and crash reports; a refusal logs the address, which the log redacts, and no header.
- **review** ([ADR-0316](../adr/ADR-0316-save-stop-message-and-follow-over-management.md)): a client with the secret can stop the instance and make it save. A save runs on the tick thread, as the periodic save does, so a client that asks again and again slows the game; the secret is the limit. Before the start only the status and `rpc.discover` are answered.

### The link between a proxy and a game instance

The messages of [ADR-0291](../adr/ADR-0291-messages-on-the-link.md) and the signed player identity in them ([ADR-0292](../adr/ADR-0292-signed-player-identity.md)) answer the [six questions](#before-you-merge-a-change). The game port of a proxy is the edge of a standalone instance, with its limits ([ADR-0293](../adr/ADR-0293-the-client-view-in-the-proxy.md)).

- **test** (`crates/orewyn/tests/it/cluster/play.rs`): the whitelist of a game instance holds for players of a proxy, as its bans do.
- **test** (`crates/orewyn/tests/it/cluster/switch.rs`): a player moves to another game instance only after it accepts them as at a login, so its bans and whitelist hold, and only an operator may run `instance`. A plugin moves players with the permission `host:clients/manage` ([ADR-0415](../adr/ADR-0415-plugins-move-players.md)).
- **test** (`edge/states/switch.rs`, `cluster/switch.rs`): a move asks the client for the new instance's cookies, at most 8 for each of its plugins and 5,120 bytes each, waits for them at most `handshake-timeout-ms`, and drops an answer that it did not ask for. The answers count against the play packet budget. **review**: no cookie reaches a log.
- **test** (`crates/orewyn/tests/it/cluster/identity.rs`): a game instance believes a player's identity only as a token that the proxy of the link signed for it, and believes each once: a replayed (also on another link), expired or altered one, or one for another instance, is refused, and only a player whose login was accepted can join. The signature does not protect against whoever holds a proxy's key.
- **test** (`orewyn::net::link`): a token's payload is at most 16 KiB. **review**: an instance remembers at most 100,000 accepted tokens for all its links, and a full memory refuses new ones; only a signed token takes a place.
- **test** (`crates/orewyn/tests/it/link/certificates.rs`): an expired certificate opens no link, whether the listener or the dialer shows it.
- **test** (`orewyn::net::link`): a message is at most 8 MiB, refused by its length prefix, from a peer that showed a certificate of the cluster. It is read to a depth of 64.
- **test** (`players/tests.rs`): a player of a proxy may have 32 MiB waiting, then is dropped. A game instance holds at most 256 logins and status requests of one link.
- **test** (`crates/orewyn/tests/it/link/places.rs`): a link listener holds at most 16 connections in the handshake, at most 4 of them from one address (an IPv6 `/64` is one address, [ADR-0614](../adr/ADR-0614-one-address-has-a-share-of-the-link-handshakes.md)). A connection over the share is closed.
- **test** (`orewyn::net::link`): the link's keep-alive and write timeouts end a silent one; its players leave and its logins give up their places.
- **test** (`edge/directory/tests.rs`, `edge/roster/tests.rs`, [ADR-0634](../adr/ADR-0634-a-proxy-bounds-its-player-entries.md)): a proxy keeps at most 10,000 entries of one game instance for its player list, and as many players of other proxies that it names. An entry of more than 16 KiB is left out.
- **test** (`protocol/tests.rs`, fuzz target `link_messages`): no message makes the reader panic. A token is read by `token::parse` (fuzz target `link_reader`), and its payload only after the signature fits.
- **review**: there is no key for this; a game instance listens on loopback by default.
- **review**: a log line names a player's UUID at most, and a message is never logged. A refused identity is logged with the proxy's name and the reason, as `warn` once for each link and as `debug` after that.

### The link between a game instance and the service instance

The writes and claims of the shared storage ([ADR-0457](../adr/ADR-0457-the-service-hands-a-key-to-one-instance.md)). A game instance can change any shared data through an honest claim and write. It cannot shut others out of a key:

- **test** (`crates/orewyn/tests/it/cluster/fences.rs`): a write or release has the stored epoch of its key, which only a claim raises, and an entry of an access list cannot be claimed ([ADR-0616](../adr/ADR-0616-a-write-has-the-stored-epoch.md)).

### External instances

The six questions for the connection of a proxy to a Paper or vanilla server ([ADR-0296](../adr/ADR-0296-external-instances.md), forwarding in [ADR-0297](../adr/ADR-0297-forwarding-to-external-instances.md)):

1. **Untrusted input.** The instance's packets are decoded by the generated codecs during login, with the frame limit of configuration. Later the proxy decodes only the few packets that it acts on and carries the other frames as they are, with the frame and decompression limits of the protocol. The client's frames get the same limits and the packet budget.
2. **Limits.** The frames that arrived together are written before more are read, at most 64 KiB and one frame at a time, so a slow side slows the other down and small compressed frames cannot fill memory. The login has `handshake-timeout-ms`, and `pre-play-timeout-ms` covers it too. A write that takes too long ends the connection.
3. **Identity.** The proxy has checked the player before it connects. The instance does not check them again: it runs with `online-mode=false`. With `forwarding = "none"` it trusts whoever reaches it; with `"velocity"` it trusts whoever knows the secret or can replay an answer read from the link. The guide says so and the proxy logs a warning at start.
4. **Authority.** The instance can send a player anything, as a server they joined directly could. It is in the cluster because the admin named it. It can also move its player to another instance with `Connect` on the BungeeCord channel, without an operator ([ADR-0484](../adr/ADR-0484-moves-on-the-bungeecord-channel.md)). An instance with `forwarding = "velocity"` holds the secret, so a taken one can sign any player for another instance with the same secret that it reaches.
5. **Failure.** A refusal, a dead address, an instance in online mode or one that should take forwarding and does not ask ends that login with a reason. Nothing else is affected.
6. **Defaults.** No external instance is configured, and one that is takes no forwarding until `forwarding = "velocity"`: the proxy then signs nothing for it.

### Connection figures

`orewyn:player/connection` ([ADR-0485](../adr/ADR-0485-connection-health.md)) counts what a client sends. The [six questions](#before-you-merge-a-change):

- **test** (`model/health.rs`): every count saturates, and a client adds at most what its packet budget lets through; the figures are one fixed-size record for each connection, never a queue.
- **review**: it is counted only after a login, from packets that the codecs decoded; no packet body is kept or passed on.
- **review**: a plugin needs no permission for it, as for the other client events, and gets no packet type, address or content.
- **test** (`crates/orewyn/tests/it/plugins/connection.rs`): a refused packet is counted and changes nothing else.
- **review**: a client that goes over its budget is disconnected as before; its last figures are lost.
- **review**: there is no key for it; without a subscriber nothing reaches the kernel.

### Backups

`/backup`, its schedule and `orewyn restore` ([ADR-0452](../adr/ADR-0452-backups-copy-the-world-folders.md)). The [six questions](#before-you-merge-a-change):

- **review**: only an operator of level 4, the console and RCON start or list backups; a restore needs the shell of the machine and a stopped instance.
- **test** (`storage/backup/tests.rs`): a restore takes only the name of a listed backup, and writes only to paths of the config, never to one that a file of the backup names.
- **review**: one copy runs at a time, and `backup.keep` bounds how many stay. The copy follows no link inside a world: it fails there.
- **test** (`config/backup.rs`): the backup folder neither holds nor is inside a world path, so a backup never copies itself.
- **review**: a backup holds what the worlds hold, player data among it, with the access rights of the files of the instance; its databases are for the instance user only ([ADR-0637](../adr/ADR-0637-owner-only-database-backups.md)).
- **review**: off by default: nothing is copied until a command or `backup.interval` asks.
- **review**: a service instance takes its backups on the schedule only ([ADR-0467](../adr/ADR-0467-the-service-instance-backs-up-its-storage.md)): no peer of a link can start, list or restore one.

### Chunks made beside the ticks

The threads that generate and light chunks, and the queue in front of them ([ADR-0550](../adr/ADR-0550-chunks-are-made-beside-the-ticks.md)). The [six questions](#before-you-merge-a-change):

- **test** (`kernel/chunks/tests/beside.rs`): the queue has a bound. A world has at most 32 steps for each thread out, one for each chunk, and starts from 2 for each thread. What it can be asked for is bounded by the tickets: the view of each player.
- **test** (the same file): a tick waits for no step, so a player who flies as fast as the move check lets them costs the instance the cores that generation may use (`tick.generation-threads`) and not its tick rate. The threads stand back for the ticks on Linux.
- **review**: chunks are handed out by the distance to the nearest player, so one who flies takes chunks from the others only where they are as near; every player's own surroundings go first.
- **review**: a step reads no input of a client but the position of the chunk. A generator plugin runs in its sandbox with the deadline of a job, and a provider that panics fails one chunk, which is logged with its world and position.
- **review**: nothing weaker is on by default, and no secret is involved.

### Pre-generation

`pregenerate` and its file ([ADR-0334](../adr/ADR-0334-pregeneration.md)). The [six questions](#before-you-merge-a-change):

- **test** (`crates/orewyn/tests/it/pregenerate.rs`): a run holds 64 chunks and their neighbours, whatever the area; the radius is at most 1,000,000 blocks.
- **review**: it works on the threads that make chunks, behind the chunks of players, and only an operator of level 4 starts one. It fills the disk as far as the area reaches, which is the operator's choice; a failing save and low disk space are reported as for any chunk.
- **review**: the file is the instance's own, read once; one that does not parse is logged and ignored.

### Names of players who are away

In online mode `op`, `ban` and `whitelist add` ask Mojang's profile service for the ID of a name ([ADR-0329](../adr/ADR-0329-offline-players-by-name.md)). The [six questions](#before-you-merge-a-change):

- **type**: a name is sent only if it is 1 to 16 ASCII letters, digits or `_`, so it cannot change the path of the request. An answer is read up to 256 KiB, and the user cache holds 1000 players.
- **review**: only a sender of level 3 or more can run these commands. At most 8 lookups wait at once.
- **review**: a request has `session-timeout-ms`, and none holds the tick.
- **test**: the address comes from the discovery document, under the TLS rule of the session check. A service that does not answer changes no list.
- **test**: a replay holds each answer and asks nobody.
- **review**: the name of a player who is looked up goes to Mojang, as with vanilla. The user cache holds names and IDs, no address.

### Placeholders

A plugin with `host:placeholders/write` sets named texts that other plugins show ([ADR-0378](../adr/ADR-0378-placeholders.md)). The [six questions](#before-you-merge-a-change):

- **test**: a name is 1 to 64 of a fixed set of characters and a value one line of at most 256 bytes. A read takes at most 64 keys, and a plugin holds at most 64 names for a player. A player's values go when the player leaves.
- **review**: the host puts the writer's ID before each name, so no plugin can pose as another.
- **review**: a value is untrusted text. `fill_placeholders` returns plain text, and a plugin that parses it as markup would let the owner of a value add clicks.
- **review**: any plugin with the read permission reads all values, so a plugin sets nothing there that another may not see.

### Profiles for plugins

A plugin with `host:profiles/read` asks for the profile of a name or a UUID ([ADR-0375](../adr/ADR-0375-plugins-look-up-profiles.md)). The [six questions](#before-you-merge-a-change):

- **test**: a name is sent only if it is 1 to 16 ASCII letters, digits or `_`, and a UUID is parsed and written again, so neither can change the path of the request. An answer is read up to 256 KiB, a plugin has at most 8 lookups open and at most 1000 answers are kept.
- **review**: a plugin pays for its own lookups. All share Mojang's rate limit for the instance's address, so the kept answers spare the logins of players.
- **review**: a request has `session-timeout-ms`, and none holds the tick.
- **test**: the address comes from the discovery document, under the TLS rule of the session check. In offline mode the instance connects to it only when a plugin with the permission asks.
- **review**: names and UUIDs that a plugin asks about go to Mojang. The log holds a failure, not who was asked about.

### Requests of plugins

A plugin with `host:http/send` sends HTTP requests ([ADR-0374](../adr/ADR-0374-plugins-send-http-requests.md)). The [six questions](#before-you-merge-a-change):

- **test** (`plugins/fetch.rs`, `instance/plugin_fetch`): a request goes only to a host that the config lists for the plugin, at an address that is public unless the host is in `private-hosts`; each redirect is checked again. The connection uses the addresses that were checked.
- **test**: a request body and an answer body are at most 1 MiB, and a plugin has at most 8 requests open. A request and its redirects have 10 seconds together, and none holds the tick.
- **review**: the lists are empty by default, so nothing is sent until the admin names a host. No listener is added.
- **test**: a replay holds each answer and sends nothing.
- **review**: a URL can carry a secret, so no log line or error holds it. A recording holds the answers, without `set-cookie`.

### Station blocks of plugins

Plugins answer what claimed furnaces, brewing stands and enchanting tables make ([ADR-0563](../adr/ADR-0563-plugins-run-station-blocks.md)). The [six questions](#before-you-merge-a-change):

- **review**: an answer is read as other item lists of plugins are (at most 256 entries, the item and its components checked); a bad one is dropped with a warning. Experience is at most 1000 points for an item, and a time at least 1 tick.
- **review**: only a plugin with `host:blocks/behaviour` can claim a station. It is asked under the deadline of a block hook, and at most once for each change of the items of a furnace or a stand, or of the screen of a table. It adds no listener, key or config.
- **review**: a player pays what the offer says at the press, so a stale screen cannot take less than the offer.

### The tab list

Plugins change the tab list through `host:display/write` ([ADR-0362](../adr/ADR-0362-plugins-control-the-tab-list.md)). The [six questions](#before-you-merge-a-change):

- **review**: a text is at most 32767 bytes. The kernel keeps one header and one entry for each plugin, viewer and player, and forgets them when the player leaves or the plugin stops.
- **review**: only a plugin with `host:display/write` can call it, and it changes only what clients show. It adds no listener, key or log line.

### Resource packs of plugins

A plugin offers resource packs through `host:resource-packs/write` ([ADR-0341](../adr/ADR-0341-plugin-resource-packs.md)). The [six questions](#before-you-merge-a-change):

- **test**: a URL is `https` with a SHA-1, a prompt is at most 32767 bytes and a plugin numbers its packs from 0 to 15, so the packs of one client are bounded by its plugins.
- **review**: the client downloads the pack from the host that the plugin names, which learns the player's address; the permission is its own for that reason. A status costs the client that sends it, under the limits on its packets.
- **review**: nothing waits for a pack. A status of a pack that was not sent is dropped. It adds no listener, key or log line.

### Fake blocks

Plugins show a player blocks that are not there through `host:display/write` ([ADR-0365](../adr/ADR-0365-plugins-show-fake-blocks.md)). The [six questions](#before-you-merge-a-change):

- **test**: a player is shown a fake at 32768 positions at most, over all plugins; a sign line is at most 1024 bytes. The kernel forgets the fakes when the player leaves or changes the world, or the plugin stops.
- **review**: a block state that does not exist is refused, since it would end the client's connection. Only a plugin with `host:display/write` can call it. It adds no listener, key or log line.
- **review**: nothing of the world, and no other player, sees a fake.

### Hidden players and entities

Plugins hide players, NPCs and entities from chosen viewers ([ADR-0363](../adr/ADR-0363-plugins-hide-entities-from-viewers.md)). The [six questions](#before-you-merge-a-change):

- **review**: the kernel keeps at most 4096 hidden things for each plugin, each with the viewers that differ, and forgets them when the plugin stops.
- **review**: only a plugin that may already show the thing can hide it. It adds no listener, key or log line beside the warning at the limit.
- **review**: hiding is not a secret from the instance: chat, messages and sounds at a place can still tell of a hidden player.

Outlines ([ADR-0383](../adr/ADR-0383-plugins-outline-entities-for-viewers.md)) follow the same rules: at most 4096 for each plugin, only of what the plugin may already show, a colour from a fixed list, and no new listener, file or key.

### Cookies and transfers

A plugin stores cookies, reads them at login and transfers players ([ADR-0343](../adr/ADR-0343-cookies-and-transfers.md)). The [six questions](#before-you-merge-a-change):

- **type**: an answer holds at most 5,120 bytes, in a login frame of at most 8 KiB. An instance asks only for the names in the manifests of the plugins that are on, at most 8 for each plugin, and drops an answer for another name by ending the connection.
- **review**: the questions cost the client that logs in, one round trip each, after the login rate limit and the session check.
- **review**: each answer is waited for with `handshake-timeout-ms`, inside the one deadline before play (`pre-play-timeout-ms`).
- **test**: the answer is a generated packet, so it is covered by the decoder tests and fuzz targets.
- **review**: a cookie is the player's claim, never a proof. A plugin that believes one checks a signature; the [guide](../guides/sdk/events.md#cookies-and-transfers) says so.
- **review**: no cookie reaches a log. A replay recording holds the cookies of each login, as it holds the rest of what players send.

### Fishing run by a plugin

A plugin with `host:players/change` puts a bite on a line, and one with `host:loot/write` rolls a catch ([ADR-0583](../adr/ADR-0583-plugins-run-fishing.md)). The [six questions](#before-you-merge-a-change):

- **review**: the items of a bite are packed items, at most 256 entries with their component limits, at most 100,000 experience points and 1,000 wear.
- **review**: only a plugin that the owner approved for the permission reaches a line. A bite on a player without one does nothing.
- **review**: nothing waits on a peer.
- **test**: the items are read by the same parser as `host:inventory`, which refuses what does not fit.
- **review**: there is no config key; `vanilla:fishing` stays on by default.
- **review**: nothing about a player is logged.

### Test instances of data packs

A test instance block reads the data packs of the default world and saves structures ([ADR-0431](../adr/ADR-0431-block-based-tests-are-read-from-the-world-folder.md)). The [six questions](#before-you-merge-a-change):

- **review**: a test instance is at most 64 KiB of JSON, a structure decompresses to at most the limit of world files and has at most 48 blocks a side.
- **review**: only a creative player of operator level 2 or more asks on the screen, and `/test` needs level 2; the files are the admin's own. A press or a `/test run` costs that tick the read of the packs and one box of blocks. `/test clearall` costs a look at the block entities of the loaded chunks and a box of blocks for each test within its radius, at most 1024 blocks; the size a block states is cut to 48 a side.
- **review**: nothing waits on the peer.
- **test**: an ID that is not a plain `namespace:path` names no file, so a screen or a pack cannot reach outside the pack or `generated/`. A file that does not parse is refused.
- **review**: there is no config key; a read-only world is never written to.
- **review**: the log gets the path or ID of a file that failed and the messages of test blocks, which the admin or an operator wrote.

### Files and paths

- **test** (`crates/orewyn/tests/it/templates.rs`): a plugin writes an export or a saved template only to a new path under `exports/`, so it cannot put a file where the instance reads one ([ADR-0613](../adr/ADR-0613-plugins-write-files-only-under-exports.md)). **review**: a plugin package is read up to 256 MiB and a recording that `orewyn replay` reads up to 1 GiB.
- **review**: a path that the instance builds from outside data (a world ID, a plugin ID, a player) is built from a validated ID or a UUID, never from a name that a client chose, and stays inside its configured folder.
- **test** (`storage/anvil/link_tests.rs`): a world from somewhere else can hold symbolic links that point out of it. A writer of a world folder creates its temporary file new, so a link at that name is removed, and it does not open a region file or `session.lock` that is a link. A linked folder inside a world is still followed.
- **test** (`tools/harness/package.rs`, `tools/witgen/mod.rs`): the plugin test harness and the contract generator write to the temporary directory only under a new random name, so a file, folder or link that another user planted is not used. The harness folder is for its user only.
- **review**: a file that holds native code or secrets (the plugin cache, the cluster keys) is written for the instance user only ([ADR-0065](../adr/ADR-0065-the-precompiled-plugin-cache.md)).
- **test** (`crates/orewyn/tests/it/secret_files.rs`, [ADR-0535](../adr/ADR-0535-owner-only-config-and-logs.md)): on Unix a generated or imported config file is created with mode 0600 and a log file with 0640. A start warns when other users can read a file that holds a secret: the config file with a password in it, the forwarding secret, `management.secret-file` and `management.tls-key`. It also warns for the cluster key of the instance, a `ca.key` beside it, and the cluster database of the instance: `service.path` or `cluster.outbox`. It warns of a `ca.key` in the certificate folder, whatever its mode.
- **test** (`crates/orewyn/tests/it/secret_files.rs`, [ADR-0628](../adr/ADR-0628-owner-only-cluster-databases.md)): on Unix a new `service.db` or `outbox.db` has mode 0600, and so do its WAL files. A file that exists keeps its mode.
- **test** (`crates/orewyn/tests/it/secret_files.rs`, [ADR-0637](../adr/ADR-0637-owner-only-database-backups.md)): on Unix a database in a backup, `service.db` or a plugin database, has mode 0600, and so does a database that `orewyn restore` puts back.
- **test** (`crates/orewyn/tests/it/secret_files.rs`): on Unix a replay recording is a new file with mode 0600, since it holds player addresses and console, RCON and chat lines. An earlier recording at `replay.path` is removed first; a link or a special file there stops the start ([ADR-0531](../adr/ADR-0531-owner-only-recordings.md)).
- Mojang data is never committed ([ADR-0011](../adr/ADR-0011-vanilla-data-not-committed.md)); a downloaded jar is checked against its SHA-1.

### Dependencies

- **check** ([`deny.sh`](../../.github/scripts/deny.sh) in [GitHub Actions](../guides/github-actions.md), and by hand; [`deny.toml`](../../deny.toml)): `cargo deny` over each committed `Cargo.lock`, those of the test plugins, the fuzz targets and the skill examples included ([ADR-0631](../adr/ADR-0631-cargo-deny-checks-every-lock-file.md)). No yanked crate, no known advisory, no unknown registry or git source, no wildcard version, only the listed licences. Run it when a `Cargo.lock` changes.
- **check** (`gh actions-lock --verify`, `zizmor` and `actionlint` in the job `Lint`): each action is locked to a commit in `actions.lock` ([ADR-0606](../adr/ADR-0606-actions-are-locked-in-a-lockfile.md)); a workflow takes a token that only reads, and puts no text of a pull request into a script. **review**: no workflow uses `pull_request_target`, reads a secret, or puts Mojang data in an artifact ([ADR-0603](../adr/ADR-0603-github-actions-check-pull-requests.md)).
- **check** (coding standards, "dependency versions"): one version requirement for each external crate in the whole workspace.
- **lint** (`unsafe_code = "forbid"`): no unsafe code outside the generated guest bindings.
- **review**: a new dependency needs a line in [ADR-0008](../adr/ADR-0008-dependencies.md) or its own ADR. Prefer crates with few dependencies; turn off default features that open the network or the file system.

## Secure defaults

`crates/orewyn/tests/it/config/secure_defaults.rs` pins these (**test** `the_security_defaults_are_pinned`; `raise-limits`, which has no default outside a plugin's table, by `no_plugin_raises_its_limits_unless_the_admin_says_so`). A change needs an ADR and a change to that table.

| Key | Default | Why |
|---|---|---|
| `online-mode` | `true` | Players are checked with the session service; `false` logs a warning at start |
| `allow-transfers` | `false` | A transfer carries no proof of where the client came from |
| `max-connections`, `max-connections-per-address` | 1024, 8 | Sockets and tasks have a bound |
| `login-timeout-ms`, `pre-play-timeout-ms`, `keep-alive-timeout-ms` | 30000, 60000, 30000 | No wait without an end |
| `proxy-protocol-trusted` | empty | No client can name its own address |
| `max-logins-per-address-per-minute` | 60 | A reconnect loop cannot spend the session service's patience with the instance |
| `max-packets-per-second` | 500 | A vanilla client sends far fewer; a flood ends |
| `services-discovery-url` | Mojang's `https` URL | The session check is on TLS |
| `plugin-limits.*` | 64 MiB, 5 ms soft, 20 ms hard, 10 s for a job, 3 traps, 1024 entities | A plugin cannot take the tick, and the entities that it makes the instance hold and tick are bounded |
| `plugins.approve-all-permissions` | `false` | A plugin runs only with the permissions that the admin approved ([ADR-0307](../adr/ADR-0307-approve-plugin-permissions-one-by-one.md)) |
| `plugins."<id>".raise-limits` | `false` | A manifest cannot raise its own limits ([ADR-0233](../adr/ADR-0233-plugins-ask-for-higher-call-limits.md)) |
| `mode`, `cluster.listen` | `standalone`, `127.0.0.1:25566` | The link listener opens only on a game or service instance, and only to this machine until the admin says more; only a proxy (to a game instance) or a game instance (to a service instance) with a certificate of the cluster gets a link |
| `http.enabled`, `http.bind` | `false`, `127.0.0.1` | A plugin opens nothing to the network on its own |
| `http.max-connections-per-address` | 16 | One address cannot take all 64 places of the listener |
| `query.enabled`, `query.bind` | `false`, `127.0.0.1` | Who can reach it reads who is online |
| `metrics.enabled`, `metrics.bind` | `false`, `127.0.0.1` | The endpoint has no password: who can reach it reads the player count and the plugin IDs ([ADR-0177](../adr/ADR-0177-one-metrics-source-and-a-prometheus-endpoint.md)) |
| `otlp.logs`, `otlp.metrics`, `otlp.traces`, `otlp.endpoint` | `false`, empty | Nothing leaves the instance unasked. An endpoint with a user, a password or a query is refused: credentials come from `OTEL_EXPORTER_OTLP_HEADERS`, are redacted everywhere, and follow no redirect ([ADR-0542](../adr/ADR-0542-metrics-are-opentelemetry-instruments.md)) |
| `rcon.enabled`, `rcon.bind` | `false`, `127.0.0.1` | RCON has no encryption, and its password gives every command |
| `management.enabled`, `management.bind`, `management.tls` | `false`, `127.0.0.1`, `true` | Whoever has the secret manages the instance |
| `events.inspector.enabled`, `replay.record` | `false` | Nothing is written about players unless the admin asks |

A config value that would remove a limit is refused, not accepted with a warning: a wait or a rate of 0, a hard deadline of a whole tick, an `http` session service on another machine.

### Defaults that are open on purpose

| What | Why | Until |
|---|---|---|
| Positions from the client are trusted | Movement validation is its own milestone ([ADR-0150](../adr/ADR-0150-movement-validation-behind-the-movement-event.md)) | [movement](../milestones/movement.md) |
| `bind = "0.0.0.0"` | A game server is public | Later listeners (RCON, metrics, Query, the cluster link) bind to loopback by default |

## What later milestones must keep

Every planned prompt applies this file ([roadmap](roadmap.md#planned-prompts)). A milestone that adds one of these adds its limits, tests and fuzz target with it, not in the security review.

| Milestone | New surface | Must hold |
|---|---|---|
| Worlds | Region files from other servers, structures, templates | Every reader is fuzzed; sizes, counts and palette indexes are checked; a broken chunk fails alone, not the world |
| Movement | Movement validation | Runs after plugins decide, so no plugin can make the instance accept a refused move; reach and speed are checked on the instance |
| Breaking and placing, inventories, fluids and portals | Block and item actions | The instance checks reach, the held item and the target; an item or NBT from a client is never trusted; network NBT has a size budget as in vanilla |
| Chat and commands | Chat, commands, ban and whitelist files | Message and command length and rate limits; a command checks its level on the instance; list files are keyed by UUID; a name never becomes a path |
| Entities and mobs, redstone, full survival | Entities, redstone, survival | Every per-tick cost that a player can cause (entities, updates, explosions, drops) has a cap that a growth curve covers |
| Proxy | The internal link | mTLS with cluster certificates, a version handshake, frame limits and backpressure; identity tokens carry a nonce and a time and are refused when repeated or old; keys are files for the instance user |
| External instances | Velocity forwarding | The secret comes from a file or the environment, has at least 12 bytes, is compared in constant time and is never logged; an instance that accepts forwarding refuses every direct login |
| Operations | Console, RCON, metrics, backups, crash reports | RCON is off by default, binds to loopback, needs a password of a minimum length, compares it in constant time and limits failed tries (on loopback by a delay, never a lockout); the management protocol is off by default, binds to loopback, uses TLS, needs a secret, checks the origin of a browser and limits message size, connections and queues; metrics bind to loopback; reports and logs hold no secret and no player address unless asked; a backup is never read from a path a client names; a resource pack URL is `https` with a hash |
| Security review | The review | The threat model above is checked against the code, the table of open defaults is emptied or justified, `cargo xtask fuzz` runs every target |
| World formats | Polar, Slime, Linear | The same rules as Anvil: limits before allocation, a fuzz target for each reader |

## Before you merge a change

A change that adds a packet handler, a host import, a file reader, a listener, a queue or a config key answers these:

1. What is the largest input, and where is that limit checked before memory is reserved?
2. What does one peer pay for, and can it make another peer pay?
3. Which wait ends it if the other side goes silent?
4. Can it panic on any input? Is there a fuzz target or a property test?
5. Is the default the safe value, and is it in the pinned table if it is about security?
6. Does anything secret or about a player reach a log?

## Review record

| Date | Scope | Result |
|---|---|---|
| 2026-12-26 | `host:instance/manage` and `ticking` of `host:instance/read`, new host imports ([#1739](https://github.com/orewyn/orewyn/issues/1739)) | Only a plugin with `host:instance/manage`, which the admin approves, sets the ticks; the arguments are numbers, a rate outside 1 to 10000 is refused; each change is one entry of the queue of the tick; nothing waits on a peer; no parser, listener or config key. A sprint or a high rate takes a core, and a freeze stops the game for everyone: that is what the permission allows. Nothing is saved or logged. |
| 2026-12-26 | Events of a plugin that is off ([#1875](https://github.com/orewyn/orewyn/issues/1875)) | An event in two installed manifests stops a start and a reload, so turning a plugin off does not free its events. Reproduced and tested ([ADR-0632](../adr/ADR-0632-an-installed-plugin-keeps-its-events.md)). No new parser, key, listener, queue or log line. |
| 2026-12-26 | Parse errors of the config and of plugin configs ([#1826](https://github.com/orewyn/orewyn/issues/1826)) | An error names line, column and reason, without the line's text or a refused value, so a typo leaves no secret in a log or on stderr. A file that an upgrade step changed has no line and names the key. Tested ([ADR-0626](../adr/ADR-0626-a-parse-error-never-quotes-the-line.md)). |
| 2026-12-26 | Events across plugins ([#1818](https://github.com/orewyn/orewyn/issues/1818)) | An event in two manifests stops a start and a reload, so no plugin raises, applies or redefines the event of another that is on; one whose owner is off is open ([#1875](https://github.com/orewyn/orewyn/issues/1875)). Tested ([ADR-0615](../adr/ADR-0615-one-plugin-defines-an-event.md)). |
| 2026-12-26 | Named permissions across plugins ([#1817](https://github.com/orewyn/orewyn/issues/1817)) | A name in two manifests stops a start and a reload, generated command names included, so no plugin lowers another's level; only the config changes it. Tested ([ADR-0609](../adr/ADR-0609-one-plugin-declares-a-named-permission.md)). |
| 2026-12-26 | The connection limits of the game port ([#1833](https://github.com/orewyn/orewyn/issues/1833)) | A connection over the total is closed at accept; one over its address's share waits in one of 16 places with the deadlines of any connection, so sockets and tasks have a bound and one address takes no place from others. No new parser, key, listener or log line; no panic on any value. |
| 2026-12-26 | The review of [#292](https://github.com/orewyn/orewyn/issues/292) at ac55400: client bytes, the plugin sandbox and permissions, file readers, the other listeners and the cluster link, `cargo deny` | New: 2 high ([#1817](https://github.com/orewyn/orewyn/issues/1817), [#1818](https://github.com/orewyn/orewyn/issues/1818)) and 3 medium findings ([#1825](https://github.com/orewyn/orewyn/issues/1825), [#1826](https://github.com/orewyn/orewyn/issues/1826), [#1827](https://github.com/orewyn/orewyn/issues/1827)), and low ones ([#1828](https://github.com/orewyn/orewyn/issues/1828)). The check for [#290](https://github.com/orewyn/orewyn/issues/290) had raised the rest ([#1831](https://github.com/orewyn/orewyn/issues/1831), [#1832](https://github.com/orewyn/orewyn/issues/1832), [#1836](https://github.com/orewyn/orewyn/issues/1836)). Readers without a fuzz target are in [#1829](https://github.com/orewyn/orewyn/issues/1829). Verified by reading, not reproduced. All are [known gaps](#known-gaps) until fixed. |
| 2026-12-26 | The threat model against the code, with the cluster link and the admin interfaces ([#290](https://github.com/orewyn/orewyn/issues/290)) | Rows added for each kind of cluster peer and admin interface, the database server, the telemetry collector and crash reports. Claims about lints, defaults and tests corrected. The gaps found are under [known gaps](#known-gaps). |
| 2026-12-26 | The reader of Linear region files ([#1418](https://github.com/orewyn/orewyn/issues/1418)) | A bucket is decompressed only to the size of its slots and anything after them is refused; the chunks of a region, bad buckets included, are at most 512 MiB; an open region unpacks a bucket once; a save over the limit fails. The fuzz target `linear_region` reaches the bucket reader. A region over 256 MiB closes when another is used and unpacks again what is then asked for. No config key; no peer or wait; nothing about a player is logged ([ADR-0528](../adr/ADR-0528-bound-a-linear-region-as-a-whole.md)). |
| 2026-12-26 | The engine contract `orewyn:mobs/api`, the host import `host:mobs/ground`, the world key `mobs` ([#1705](https://github.com/orewyn/orewyn/issues/1705)) | The import needs `host:mobs/ground` and a live world handle; a path query is checked as one of `host:paths`, and each call has the deadline of its plugin. The answers of `think` are read by a bounded reader that refuses bad bytes; only mobs that were asked take an answer. A drive is moved by physics as a vanilla one. A trapping mind costs a few calls and then a wait of up to a minute. The key is empty by default; nothing about a player is logged. |
| 2026-12-26 | `sleep`, `wake`, `set-respawn-point`, `clear-respawn-point`, `bed` and `respawn-point` of `host:players`, `dimension` and `clock` of `host:worlds/read`; the config key `vanilla:sleep` ([#1661](https://github.com/orewyn/orewyn/issues/1661)) | They need `host:players/state`, `change` or `host:worlds/read`. The arguments are handles and numbers: a block outside 30,000,000 across and 4,096 up, and a yaw that is not finite, are refused; no memory is reserved by their size. Changes join the queue of the tick as every other change; the plugin pays for its own calls and nothing waits on a peer. No panic on any value. The switch is on by default, as before, and weakens no security. Respawn points are saved as before; nothing is logged. |
| 2026-12-26 | `host:blocks/level` and `orewyn:block/behaviour`, a new host import and a claim in the manifest ([#1533](https://github.com/orewyn/orewyn/issues/1533)) | Only a plugin with `host:blocks/behaviour`, which the admin approves, can claim or call; outside a claim call every function fails. A section is 4096 states, a set takes numbers that are checked (the state exists, the chunk is loaded, the world is the call's) and at most 32,768 blocks a call; the call has the deadlines of any call. The host keeps one copy of each section that a plugin read, so no more than the loaded sections, and drops those of unloaded chunks. The plugin pays for its own calls; nothing waits on a peer. The host reads no bytes, so there is no parser; packing has property tests (`orewyn_shared::world::packed`). No config key; a claim is off until the permission is approved. Nothing about a player reaches it or a log. |
| 2026-12-26 | The `edit_book` play packet, now handled | At most 100 pages of 1024 characters and a title of 32, bounded by the generated codec and checked again by the kernel; only the writable book in the sender's own hotbar or off hand changes; what a plugin writes back passes the same limits; one book of a player waits for plugins at a time; nothing waits on the peer; no panic on any value; no config key; the text is not logged ([ADR-0580](../adr/ADR-0580-interact-and-more-player-acts.md)). |
| 2026-12-25 | `host:telemetry/write`, a new host import | Only a plugin with `host:telemetry/write` can call it. The arguments lie in the memory of the plugin, which is limited; a call keeps at most 16 attributes with 1 KiB of text each; a plugin has at most 32 metrics, 256 sets of attributes and, in a call, 32 open spans, which end with the call; what was left out is logged once for each rule. Log lines cost what those of `host:log/write` cost. Nothing waits on a peer: the exporters drop when a collector is slow. The decoder returns `None` on bad bytes and has a test. No config key; metrics and traces stay off by default. Names are in the namespace of the plugin, so it cannot pass for the instance; text in lines and spans passes the redaction, text on metrics does not, which the guide says. |
| 2026-12-25 | `host:cluster/services` and the call messages of the service link, a new host import, packet handlers and queues | A call and an answer are at most 256 KiB, checked in the host import before the call is queued, and by the link's frame limit; a plugin has 16 open, a link 256 and the service instance 1,024, and an instance loads no call that a plugin did not ask for in `permissions.cluster-services` and the admin approve; a call runs up to the hard deadline of its provider, one at a time, so a plugin can delay the calls of others by its open calls and no more; a link that ends answers each open call, and a provider always returns or traps; the decoder of the values returns `None` on bad bytes and has a test, and wrong arguments are refused before the provider runs; no config key; a value is not logged. |
| 2026-12-25 | The `sign_update` play packet, a new packet handler | Each of the four lines is at most 384 characters, bounded by the generated codec; the kernel writes only the sign on which this player's editor is open, within reach, outside spawn protection and unwaxed, and keeps one such editor a player, dropped when it leaves; legacy formatting codes are removed; nothing waits on the peer; no panic on any value; no config key; the text is not logged. |
| 2026-12-25 | Data pack test instances and structure saving, a new file reader and writer | See [Test instances of data packs](#test-instances-of-data-packs). |
| 2026-12-25 | Functions and function tags of data packs, a new file reader and a new way to run commands | The files are an admin's, read once at the start: at most 1 MiB a file, 64 MiB in all and 100,000 files a pack, names that cannot leave their folder, no link to a folder followed; a broken file is named in the log and left out. Running them is bounded by `max_command_sequence_length` (at most 1,048,576) for a call and for a whole tick, a macro line by 64 KiB, nesting on the program's stack by 32. Only `function` of level 2 calls one; functions run at level 2 or the caller's. No key, no listener ([ADR-0515](../adr/ADR-0515-functions-run-from-a-stack.md)). |
| 2026-12-25 | Template pools, processor lists and structures of data packs and `<world>/generated`, a new file reader | The files are read when an operator of level 2 or more presses Generate. A structure passes the checks of a structure block's file (48 blocks a side; 8 MiB compressed and 8 MiB decompressed), with at most 256 jigsaws and 16 palettes; a pool or processor list is at most 1 MiB; a pool has at most 4096 entries by weight, each weight 1 to 150; an ID that could leave its folder names no file; a file that cannot be read fails that press with a log line; no config key ([ADR-0461](../adr/ADR-0461-jigsaw-blocks-read-the-data-packs.md)). |
| 2026-12-24 | The `set_test_block` and `test_instance_block_action` play packets, new packet handlers | The message of a test block is at most 32767 characters and each identifier is bounded by the generated codec; the kernel acts only for a creative player of operator level 2 or more on a block of the named kind; a press writes at most 27 blocks and a world has at most one test that waits; nothing waits on the peer; no panic on any value; no config key; nothing is logged. |
| 2026-12-24 | The `interact` play packet, a new packet handler | The packet has a fixed size and is decoded by generated code; only an entity that the client shows can be named, and the kernel checks the player's mode, world and reach before it acts; it costs one packet of the sender's budget; nothing waits on the peer; an unknown entity is ignored; no config key; nothing is logged. |
| 2026-12-24 | `host:paths/query`, a new host import with a queue | The call is at most 1 MiB and 1,024 waiting queries a plugin, checked before a query is queued; each number of a query is bounded, so one search visits at most 1,024 nodes; a world visits 5,000 nodes a tick, so a plugin delays others by its own queue and no more; nothing waits on a peer; the decoder returns `None` on bad bytes; nothing about a player is logged. |
| 2026-12-22 | Login and encryption, framing and limits, denial of service, the plugin sandbox and permissions, config defaults, Anvil and NBT readers, dependencies, the plans to the stable release | Fixed with tests: packet floods in play, no total deadline before play, a second login of one player, logins without a rate limit, list preallocation from claimed counts, session answers without a size limit, a session service over plain `http`, timeouts of 0, `.mcc` files of any size. Findings in `orewyn::net`, `orewyn::kernel` and `orewyn::plugin::host` went to the threads that own those crates. |
| 2026-12-24 | `host:schedule/timers`, a new host import with a queue | A name is at most 256 bytes and a plugin has at most 1,024 timers, checked before a timer is queued; the calls of a tick are one for each name; a plugin pays for its own timers, and a due one is one message to each copy it is for; nothing waits on a peer; no decoder, and `ticks` is checked above 0; a name is the plugin's own text and is not logged. |
| 2026-12-24 | `host:rays/query`, a new host import | The call is at most 1 MiB and 4,096 rays, checked before it is decoded and traced; points are finite, each filter list holds at most 64 entries, a margin is 0 to 16 and the blocks crossed are at most 65,536 a call, checked before any ray runs; nothing is queued, written or kept, and nothing waits on a peer; the decoder returns `None` on bad bytes. The answer tells the positions of players, which the permission `host:rays/read` guards and which is not logged. |
| 2026-12-24 | `host:sensors/query`, a new host import with a queue | The call is at most 256 KiB, checked before it is decoded; a plugin asks about at most 4,096 mobs a tick, checked before a batch is queued, each follow range is 0 to 128 and each list of an answer at most 256; a plugin names only its own entities as mobs; the queue empties in the same tick and nothing waits on a peer; the decoder returns `None` on bad bytes. The answer tells the positions of players, which the permission `host:sensors/read` guards and which is not logged. |
| 2026-12-24 | `host:saved-worlds`, two new host imports, and the config keys `worlds.saved-folder` and `worlds.max-saved` | A name is a checked world ID without `/`, so no path leaves the folder; the folders are bounded by `max-saved`, checked before an op is queued, and links are not followed by a copy; only a folder with a record that no config path touches is deleted, which needs its own permission; nothing waits on a peer; no decoder; a world name is logged, nothing about a player. |
| 2026-12-24 | The `set-*` functions of `host:worlds/manage` and the settings readers of `host:worlds/read`, new host imports | Every value is checked at the call with the limits of the command: numbers are finite, a border is 1 block to vanilla's largest width, a rule value fits its rule. Each set is one queued change, bounded by the call deadline as other world changes are; nothing waits on a peer; no decoder beyond words; the plugin names only a world it holds a handle of; nothing about a player is logged. |
| 2026-12-25 | The `set_structure_block` play packet, a new packet handler, and a structure file read at its Load button | The name is at most 32767 characters and the metadata 128, sizes and offsets are clamped to 48 and integrity to 0 to 1; the kernel acts only for a creative player of operator level 2 or more on a structure block; a name that could leave its folder is refused; a file is read through the bounded gzip reader and refused above 48 blocks a side; a press reads or writes at most 48 blocks a side, on the tick, as vanilla does; nothing waits on the peer; no config key; only a failed file is logged, with its structure ID. |
| 2026-12-25 | The `entities` of a structure file, and the structures that a redstone signal saves to memory | A file lists at most 4096 entities and is read through the bounded gzip reader; each entity is read by the reader of chunk data, gets a new UUID and is placed only in a loaded chunk; a plugin's entity is restored only with components that the plugin has at that version and within its entity limit; this happens only for a load block, which an operator sets up; a signal presses a button once until it ends, a change that the server's own block updates bound; what is kept in memory is one structure of at most 48 blocks a side for each name that an operator typed, dropped at a stop; no listener or config key. |
| 2026-12-25 | Built-in commands run by a click on a sign, at operator level 2 whoever clicks | The commands are those in the sign's block entity, and run only with `allow_op_features`; typed text is stored as plain strings and makes no click event; only operators, plugins and the saved world write that data (the item data of signs is applied for operators only); the click passes the same reach and use checks as any block use; at most four commands a click, one for each line; no queue, listener or config key. |
| 2026-12-25 | Plugin commands and dialogs of a clicked sign, and the `custom` click of a client as a plugin event | The sign acts only with `allow_op_features`, at level 2. A client's `custom` click is a claim: the `orewyn:` IDs are not handed on, the packet is inside the screen budget, its payload is read by the bounded NBT codec and passed on only up to 32 KiB of SNBT; no key, no new listener or file reader; a plugin checks the ID and what it acts on. |
| 2026-12-26 | `host:entities/any`, a new host contract of twelve imports, with a permission of its own | It needs `host:entities/any`, which lets a plugin hurt, move and remove every player and entity, so no other permission grants it; the UUID, finite coordinates and angles, the velocity (at most 3.9), the damage (at most 1024), the effect, the attribute and its range, and at most six readable items are checked before anything is queued; each call is one queued operation, applied at the end of the tick, and does nothing on a UUID that nothing has; no file reader, listener or config key; nothing about a player is logged ([ADR-0642](../adr/ADR-0642-plugins-act-on-any-entity.md)). |
| 2026-12-25 | `host:entities/write.restore`, a new host import that places saved entities | The list is at most 4 MiB and 4096 entities, riders counted and stacked at most 4 deep, a tick for each plugin, checked before it is queued; a cut or bad entry refuses the call; orewyn's own keys (owner, components, values, synced data) are taken off, non-finite numbers and far hanging blocks are not used, and falling blocks, primed TNT and loose items and orbs are left out; each entity is read by the reader of chunk data, gets a new UUID and is placed only in a loaded chunk; it needs `host:entities/write`; no listener or config key. |
| 2026-12-25 | `host:entities/write.restore-tagged` and `remove-restored`, two new host imports | `restore-tagged` has the limits of `restore` and adds one short string to each entity, under a key that is taken off the plugin's data first, so a file cannot name another plugin; `remove-restored` needs `host:entities/write`, queues one operation and takes away only entities whose note holds the calling plugin and the tag, in the loaded chunks of a world that the plugin holds a handle of, without drops; no listener or config key. |
| 2026-12-25 | `open-book` and `open-sign-editor` of `host:dialogs/write`, two new host imports, and `sign_update` answering a plugin's editor | A book is at most 100 pages and 256 KiB and a line at most 384 bytes, checked before the text is read; a player has one editor, kept with its fake blocks and dropped when it leaves; only the sign position of that editor answers it, once; nothing waits on the peer; the readers return an error on bad bytes (`host_dialogs/screens.rs` has a test); no config key; neither the pages nor the lines are logged. |
| 2026-12-25 | `host:vanilla-data/files`, a new host import and file reader | A plugin names a path of plain names only, resolved with its links and refused outside `data/vanilla/<version>` (`host_vanilla/tests.rs`); an answer is at most 1 MiB, the host keeps at most 128 MiB of files for all plugins, and data of another extraction is refused; only the admin writes the files; it needs `host:vanilla-data/read`; no queue, listener or config key. |
| 2026-12-26 | Acts on entities and projectiles that wait for plugins, a new queue; `interact` and `attack` now change armour stands, item frames and paintings | An act waits only while a plugin watches its event, for one tick. Each one comes from a packet of the sender's budget, or from a projectile or a line, which hold one waiting hit or bite each; an entry holds one act and the few stacks of its drops. A player who left gets no event and the entry is dropped. A frame, stand or painting changes only for a player who is not a spectator and reaches it; what the act needs is checked again when it is applied, so a repeated packet does nothing twice. Nothing waits on a peer (the events time out open); no panic on any value; no config key; nothing is logged ([ADR-0581](../adr/ADR-0581-acts-on-entities-and-projectiles-are-held-back.md)). |
| 2026-12-25 | `host:entities/read.entities`, a new host import; the config key `plugin-limits.entities`; more conditions of spawn rules | The import takes only a world handle and needs `host:entities/read`; it answers only the caller's own entities, at most `plugin-limits.entities` of them, each with its components of bounded size, and the copy into the plugin counts against its memory and deadline; the same number bounds the mobs of one `drive`; a manifest has at most 256 rules, each list of a rule at most 128 entries, all read at load; nothing waits on a peer; no panic on any value, and a name that the data does not know spawns nothing; the key is 1 to 1,000,000 and defaults to the old fixed 1,024, so a plugin gets more only when the admin says so; nothing about a player is logged ([ADR-0559](../adr/ADR-0559-one-plugin-runs-every-mob.md)). |
| 2026-12-26 | `host:blocks/read.section`, a new host import | It needs `host:blocks/read` and a live world handle; the arguments are five numbers, any value of which gives an answer of at most 16 KiB and no panic, as a section outside the loaded chunks or the height of the world has no states; it loads and generates nothing; no queue, listener, file reader or config key; nothing is logged ([ADR-0575](../adr/ADR-0575-a-plugin-reads-a-section-in-one-call.md)). |
| 2026-12-25 | `orewyn:world-gen/structures`, `host:old-chunks/read` and the entities of a generated chunk | The answers of a generator are read by bounded readers that return an error on bad bytes (`codec/search.rs`); entities are read by the reader of saved chunks, and one that cannot be read stays data; `host:old-chunks/read` needs its permission, takes a live world handle and reads only that world's storage, one chunk a call; calls have the plugin's deadlines; no listener, queue or config key. |
| 2026-12-26 | `host:clients/read.riding`, a new host import; the events `orewyn:player/mount`, `dismount` and `vehicle-move` | The import takes only a player handle and needs `host:clients/read`. A move of a vehicle joins the same bounded action queue as a move of a player, one that holds no finite number is dropped at the edge, and only the rider who steers raises the event. The instance checks an accepted move as before. A cancel holds the driver's moves until the client is back, so it can only take away. Nothing is computed for events that no plugin subscribes to |
| 2026-12-26 | Plugin commands run by `execute` and functions, and `command-result` of `host:display/write`, a new host import | A plugin command there needs the level of the source (a function runs at level 2 or its caller's), so a data pack file, which only an admin writes, can now call a plugin. Each call counts against `max_command_forks` or `max_command_sequence_length` and has the call deadline. `command-result` carries one number and names only a command that waits, so a wrong number is ignored; a result is at most one queued change a call; no decoder, key, queue or listener; nothing is logged ([ADR-0565](../adr/ADR-0565-plugin-commands-run-where-they-stand.md)). |
| 2026-12-26 | New argument kinds of plugin commands, read from a typed line | A line is at most 256 characters from a player, so the SNBT reader, the range and ID checks and the selectors of a `message` work on bounded text; a selector needs level 2 and is the one that other arguments use; a client is only told of registries of a fixed list, so a plugin cannot make it leave; no key, queue or listener; nothing is logged beyond the command line as before. |
| 2026-12-26 | A plugin's command takes the name of a built-in command that changes a game | Installing the plugin is the admin's decision; its command does only what the plugin's permissions allow, at the level that the plugin asks for, so it gives no right that another name would not. The commands that operate the instance, its access lists and its shutdown cannot be taken. No key, queue or listener ([ADR-0566](../adr/ADR-0566-a-plugin-takes-a-vanilla-name.md)). |
| 2026-12-26 | `host:commands/run`, a new host import with its own permission: a plugin runs a command line and reads its result | The admin approves the permission, which gives a plugin the commands of level 2, as a data pack function has, also when nobody typed anything. It gets a higher level only up to that of a command of standard input, RCON or a function that waits while the line runs, named by a number that a plugin with the permission could guess. A line is at most 32 KiB and the place exactly 40 bytes; a world, player or entity that does not exist is not used. Lines go 32 deep and at most 65,536 a tick, each also counted against `max_command_sequence_length`, and each plugin call has its deadline; past a limit the line is dropped and logged. No listener, key or file reader; a refused line is told only to who hears the command ([ADR-0567](../adr/ADR-0567-a-plugin-runs-a-command.md)). |
| 2026-12-26 | `host:entities/read.placed` and `write.turn-stand`, `dress-stand` and `set-frame`, four new host imports | `placed` needs `host:entities/read`, takes a world handle and a finite point and radius, and answers only what loaded chunks hold, copied into the plugin against its memory and deadline; the three changes need `host:entities/write`, check the UUID, finite angles, the turn (0 to 7) and at most six readable items before anything is queued, apply at the end of the tick and do nothing on a gone or other entity; no file reader, listener or config key; nothing about a player is logged ([ADR-0518](../adr/ADR-0518-plugins-name-placed-entities-by-uuid.md)). |
| 2026-12-26 | `host:players/state.name`, a new host import | It needs `host:players/state`, takes a live player handle and returns the name that the player joined with, which join events give already; no queue, listener or config key; nothing is logged ([ADR-0601](../adr/ADR-0601-a-plugin-reads-a-player-s-name.md)). |
| 2026-12-26 | `host:cache/shared`, a new host import and a new store, and the config key `plugin-limits.shared-cache-mib` | A key is at most 256 bytes and a value at most the call can hand over; each plugin has its own cache of at most `shared-cache-mib`, keys and entries counted, and at most 4,096 claims are remembered (`shared_cache/tests.rs`); no plugin reads another's values; a wait that would never end is refused and every wait stops within its call's deadline, a claim ends with its call; needs `host:cache/use`; no decoder, listener or file reader; no panic on any value; nothing is logged ([ADR-0596](../adr/ADR-0596-the-copies-of-a-plugin-share-a-cache.md)). |
| 2026-12-26 | `host:display/write.command-success`, a new host import: a plugin tells the operators and the log what its command changed | It needs `host:display/write`. The text is at most 32 KiB and is read by the bounded text decoder; control characters become spaces, so it cannot forge a second log line. The plugin names the source, so it can claim another sender; the log line carries `plugin.id`. Operators hear it only while `send_command_feedback` is on and the log only while `log_admin_commands` is on; nothing is queued past the tick, no key or listener ([ADR-0599](../adr/ADR-0599-a-plugin-reports-what-its-command-changed.md)). |
| 2026-12-26 | `host:registry/read.snbt`, a new host import and a reader of a plugin's text | It needs `host:registry/read`. The text is at most 32 KiB, checked before it is read; the reader is the one of typed commands, with vanilla's limit of nesting, and returns an error on bad text; nothing is kept, queued or logged; no key or listener. `<x:item>` passes on the components of a typed line after it checked the item ID, and the instance checks them again when the item is given ([ADR-0597](../adr/ADR-0597-a-plugin-reads-the-text-of-an-argument.md)). |
| 2026-12-26 | `host:commands/run.resolve`, a new host import: a plugin resolves selectors, positions and rotations for a source | It needs `host:commands/run`. The words are at most 32 KiB and are read by the readers of typed commands; a selector needs a level of 2 and the level is capped as for `run`; it counts in the same 32 levels and 65,536 a tick; the answer holds the UUID, type and position of what matches, copied into the plugin against its memory and deadline; nothing is queued past the tick or logged; no key or listener ([ADR-0598](../adr/ADR-0598-a-plugin-resolves-words-of-its-own.md)). |
| 2026-12-26 | `host:commands/run` gives a line the level 3 or 4 of the operator who typed the plugin command | Only for the same plugin, sender and tick, capped by the level the player has when the line runs; the number of a waiting command now gives its level only to its own plugin and sender. A player below level 3 types nothing that raises a level, and a saved source loses it with the tick. A plugin with the permission could run a line of its own choosing as that operator while they use one of its commands, so approving `host:commands/run` for a plugin trusts it with what its operator users may do ([ADR-0600](../adr/ADR-0600-a-plugin-runs-a-line-at-the-sender-s-level.md)). |
| 2026-12-26 | The findings that the review of 2026-12-22 left open ([#291](https://github.com/orewyn/orewyn/issues/291)) | Each has a limit and a test: the share of the action queue for each player, the size and rate of plugin log lines, the permissions of the plugin cache directory; the budget of network NBT was already built. Nothing new waits on a peer, no config key ([ADR-0306](../adr/ADR-0306-limits-the-review-left-open.md)). |
| 2026-12-26 | The reader of structure files, whose blocks now share the state of their palette entry ([#1827](https://github.com/orewyn/orewyn/issues/1827)) | A file of tens of KiB expanded to about 2 GiB, because each of up to 48³ blocks copied up to 32 properties. A block now holds a shared reference; the other limits of the file are unchanged, and no file that loaded before is refused. No new reader, queue or config key ([ADR-0625](../adr/ADR-0625-structure-blocks-share-their-state.md)). |
| 2026-12-26 | `host:players/state.online` and `host:worlds/read.seed` and `game-time`, three new host imports | They need `host:players/state` or `host:worlds/read`; the last two take a live world handle, `online` returns 8 bytes for each player online; the seed lets a plugin work out terrain and ores, which the admin grants with the permission; no queue, listener or config key; nothing is logged ([ADR-0610](../adr/ADR-0610-a-plugin-reads-who-is-online-and-a-world-s-seed-and-age.md)). |
| 2026-12-26 | The answer of `host:commands/run.resolve` is bounded ([#1825](https://github.com/orewyn/orewyn/issues/1825), CWE-789, CWE-770) | At most 128 words a request and 65,536 matched entities and players an answer, checked while the answer is collected; past a limit the answer is an error and holds no values. No new import, listener, queue, file reader or config key ([ADR-0630](../adr/ADR-0630-the-answer-to-resolved-words-is-bounded.md)). |
| 2026-12-26 | `host:worlds/manage.set-default-game-mode`, a new host import | It needs `host:worlds/manage`, takes one of four words and queues one change, applied as `/defaultgamemode` applies it; no queue of its own, listener, file reader or config key; nothing about a player is logged. |
| 2026-12-26 | The low findings of the review ([#1828](https://github.com/orewyn/orewyn/issues/1828)) | A spectator's click moves nothing; a start warns of a readable cluster key and of a `ca.key` on an instance; compound names from a file are indexed; a data pack file over its limit counts against the total; a test environment and the command answers of a plugin are bounded; stored data is upgraded under the budget of stored NBT. One new queue, the answers that wait, which holds at most 65,536 answers of each plugin; no new reader, listener or config key ([ADR-0638](../adr/ADR-0638-command-answers-over-a-share-wait.md)). |
| 2026-12-26 | The gaps beside #1828 ([#1944](https://github.com/orewyn/orewyn/issues/1944)) | A spectator swaps no hands and uses no button, trade, beacon or crafter slot of a screen; the plugin commands that a plugin's lines run are bounded in a tick. No new queue, reader, listener or config key; the warning names the plugin and is logged once a tick for each ([ADR-0640](../adr/ADR-0640-plugin-commands-of-lines-have-a-share.md)). |

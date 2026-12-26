# Milestone: chat and commands

This is the prompt for the chat and commands milestone. It follows the roadmap entry "Chat, commands, vanilla operator levels (ops.json, levels 0 to 4)". A noticeboard is where people talk and where the rules of the garden hang. After it, orewyn is a playable creative server, ready for minigames.

Status: partly built on 2026-12-22, before the milestones under it. Built: chat, the command registry, the commands that need no blocks or items, plugin commands and named permissions, the access lists and the day cycle. Open:

- A check with a vanilla client.

Built since: `give`, `clear`, `setblock`, `fill`, `locate` ([ADR 0591](../adr/0591-setblock-fill-and-locate.md)), `locate poi` ([ADR 0680](../adr/0680-locate-poi-searches-the-blocks.md)), block data in `setblock` and `fill` ([ADR 0694](../adr/0694-block-data-in-setblock-and-fill.md)), the day cycle in vanilla's files ([ADR 0590](../adr/0590-world-time-in-vanillas-files.md)), clickable positions ([ADR i0168](../adr/i0168-a-span-suggests-a-command.md)), plugin commands from the console and RCON ([ADR i0430](../adr/i0430-the-console-runs-plugin-commands.md)), the `chat-fanout` benchmark and `docs/guides/configure.md`.

Decided: the vanilla commands stay built into the kernel, with `commands.disabled` to turn one off, instead of first-party plugins ([ADR 0206](../adr/0206-one-command-registry.md)). The lobby and match minigame example is dropped: the owner asked for every example plugin to go ([ADR 0525](../adr/0525-no-example-plugins.md)).

Check the rest of this prompt against what was built, and against the [roadmap](../design/roadmap.md), before you continue.

---

You are a senior Rust engineer. You build the chat and commands milestone of orewyn, on top of the fluids and portals milestone. Read `AGENTS.md`, `docs/design/`, the skills in `skills/` and the earlier milestone prompts first. The rules, checks and principles of earlier milestones still apply. This prompt adds to them and does not repeat them.

Goal: players chat and run commands, operators have vanilla levels, plugins add commands with completion, and a minigame needs no outside tool.

Project context:

- [client events](client-events.md) reads `ops.json` and gives plugins a query for a player's operator level, and menus. This milestone builds on both.
- Plugins send styled messages since the plugin display milestone. Login events exist since the event pipeline milestone.
- The Java client signs chat. The protocol schema already decodes it.

## Can start

- After the movement milestone for chat and commands. Commands that act on blocks or items need the breaking and placing milestone and the inventories milestone.

## Scope

In scope:

- Chat as an event: cancel, change the text, choose recipients (set operations), change the format.
- Commands: a command tree sent to the client, argument types and suggestions, registration by plugins under their ID, conflicts found at load.
- Vanilla commands as first-party plugins (`vanilla:commands/...`), so each can be turned off. The list: help, list, msg, say, me, teleport, gamemode, give, clear, setblock, fill, time, seed, setworldspawn, kick, ban, ban-ip, pardon, whitelist, op, deop, stop, locate.
- `whitelist.json`, `banned-players.json` and `banned-ips.json` in the vanilla formats, read and written. `ops.json`, which the client events milestone only reads, is also written, and a change applies at once.
- A named permission check for plugins, beside the operator level query of the client events milestone.
- The instance accepts commands on standard input, with operator level 4.
- The running day cycle and moon phase for each world, saved as vanilla saves them, with a world time that plugins can read. It comes here, and not in the weather and sleep milestone, because mob spawning (the mob AI milestone) needs it. The owner approved this on 2026-12-21.

Out of scope:

- A permissions system beyond operator levels ([overview](../design/overview.md)). Commands for later features arrive with those features. The full console, RCON and logs view (the operations milestone).

## Design and rules

- Signed chat: orewyn does not enforce signatures in this milestone. It sends chat as unsigned messages that the client accepts, and the config key `enforce-secure-chat` is refused with a reason. Read the current chat flow first.
- Player text is never parsed as formatting unless a plugin asks. Messages have length and rate limits, as vanilla.
- A command runs in the region of its sender. A command that acts elsewhere sends a message and answers in a later tick.
- A named permission is a name with the operator level it needs: the manifest gives the default and the admin can change it. There are no groups and no grants to single players ([overview](../design/overview.md)).
- A plugin command without a permission runs for everyone; one with a permission runs for the level of that permission.

## Shared and reused code

Reuses:

- The `ops.json` reader and operator level query of the client events milestone. The other list files share its reader, and one writer serves all four.
- The generated chat and command tree codecs of `orewyn-protocol` (`schema/java/play/chat.toml`, `server_chat.toml`, `commands.toml`).
- The event pipeline's merge rules: value for the chat format, set operations for the recipients ([events](../design/events.md)).
- `orewyn::text` (`mini`, `legacy`), `RateLimit` in `cooper`, and the styled messages of `host:display`.
- The login event of the event pipeline milestone for bans and the whitelist, the kick of the player control milestone, the block batches of the breaking and placing milestone, the item stacks of the inventories milestone, and the structure lookup of the structures milestone for `locate`.
- `plugins/example/lobby`, which becomes the example minigame, and `orewyn-sdk-test`.

Builds for later:

- A command registry with one parser and suggestion engine for players, plugins and standard input: the remaining vanilla commands (the weather and sleep milestone), and the console, RCON and command blocks (the operations milestone).
- `vanilla:commands` as one small file for each command, with a coverage test against vanilla's command list that names the milestone of each missing one: the weather and sleep milestone finishes it.
- Chat delivery behind one function that takes recipients, so that the cluster services milestone can carry chat across the cluster.
- One store for the operator, ban and whitelist lists, which the cluster services milestone shares across the cluster.

## Testing

Integration tests assert what a client observes.

- Two clients chat; a plugin changes the format and removes one recipient.
- The command tree the client receives matches the sender's level; a level 0 player cannot run `stop`.
- `op` raises a player's level: the client gets the new command tree, a plugin's named permission check changes, and `ops.json` opens in vanilla.
- A plugin command completes its arguments. Two plugins with one command name stop the load.
- Ban and whitelist files from a vanilla server work.

## Benchmarks

- `chat-fanout`: 1 to 512 players. Delivery is players times messages; the cost for one delivery stays flat.

## Docs and decisions

- `docs/design/plugins.md` (commands, permissions), a commands guide, `docs/guides/configure.md`, `docs/glossary.md` (operator level).
- Skills: a new skill `orewyn-commands`; `orewyn-game-logic` covers chat.
- `README.md`, `docs/README.md`, `docs/design/roadmap.md` (mark done when it is) and `cargo xtask docs`.
- An ADR for each decision.

## Acceptance criteria

- [ ] `cargo xtask check` passes.
- [ ] Day and night pass as in vanilla, a client sees it, and the time survives a restart.
- [ ] Chat and each listed command work with a vanilla client.
- [ ] ~~A lobby and match minigame example runs with blocks, menus and commands.~~ Dropped with the example plugins ([ADR 0525](../adr/0525-no-example-plugins.md)).
- [ ] A plugin checks a named permission, and the admin can change its level.
- [ ] Docs, skills, ADRs and the glossary are updated as listed.

## How to work and report

1. ADRs: chat signing, the command registry. 2. Chat. 3. Command tree and SDK. 4. Vanilla commands and files. 5. The example minigame and docs.

Push each step to `main` as conventional commits; each commit passes `cargo xtask check`. Ask before you change the scope or the acceptance criteria. Report as in the overworld milestone.

## Decisions on the planning questions

The planner made these choices on 2026-12-21; each stands unless the owner changes it.

1. Secure chat is not enforced. Say if your instance needs signed chat and reporting; that is more work.
2. Ban and whitelist are included, because the vanilla operator tools need them.

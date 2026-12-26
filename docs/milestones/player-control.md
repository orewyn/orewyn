# Milestone: player control

This is the prompt for the player control milestone. It follows the roadmap entry "Player control for plugins". A scarecrow guards the field: it stands among the crops, watches and chases off what does not belong. A plugin that polices players needs these features, and the owner put them on the critical path on 2026-12-21.

Status: planned on 2026-12-21. Runs beside the overworld milestone. Done so far: kick, setback teleport, game mode and abilities ([ADR 0111](../adr/0111-host-clients-and-the-setback-rule.md)); client information, latency and the flying flag ([ADR 0114](../adr/0114-client-information-and-latency.md)); plugin settings ([ADR 0116](../adr/0116-plugin-settings.md)). The tests run each function at instance, world and region scope. Open: settings that change on reload (a restart applies them).

---

You are a senior Rust engineer. You build the player control milestone of orewyn, on top of the agent skills milestone. Read `AGENTS.md`, `docs/design/`, the skills in `skills/` and the earlier milestone prompts first. The rules, checks and principles of earlier milestones still apply. This prompt adds to them and does not repeat them.

Goal: a plugin can act on a player's connection. It can kick a player with a reason, move a player back to a position (a setback), read and change the game mode and abilities, read what the client said about itself in configuration, read the connection's latency, and read its own settings from the instance config.

Project context:

- Players join as spectators in a void world ([ADR 0020](../adr/0020-join-as-spectator-in-the-void.md)); the overworld milestone sends chunks and keeps them spectators. Movement is trusted ([ADR 0070](../adr/0070-positions-without-validation.md)) until the movement milestone.
- Plugins reach players through host contracts that the host answers itself (`host:players/message`, `host:worlds/manage`). A request is queued and applied after the plugin calls of a tick, in the order asked.
- Track A of the overworld milestone works in `crates/orewyn/src/edge`, `crates/orewyn/src/tools/testclient` and `crates/orewyn-sdk`. Keep each push small and rebase before each push.

## Where each need goes

| Need | Milestone |
|---|---|
| Kick a player in play, with a reason | player control |
| Setback: teleport a player to a position and rotation | player control |
| Client information from configuration: brand, `minecraft:register` channels, client settings | player control |
| Game mode and abilities, read and change | player control |
| Keep-alive round trip time of a connection | player control |
| Per-plugin settings in the instance config | player control |
| A movement event for each move packet, cancellable, with position, rotation, on-ground and the horizontal collision flag | movement |
| A ping and pong transaction primitive, with the answer as an event | movement, beside the movement event, because both are what a check orders by |
| Custom payloads in play, as an event | movement |
| Swing, dig, place and held slot events | breaking and placing |
| Attack and interact entity events | combat, after the entity framework of the entities milestone |
| Staff alerts: a query for operators and permissions | chat and commands, with operator levels |

## Scope

In scope:

- A host contract package `host:clients`, with two interfaces like `host:worlds`: `read` for what a plugin can see and `manage` for what it changes.
  - `read`: `client-info(player)`, `latency(player)`, `game-mode(player)`, `abilities(player)`.
  - `manage`: `kick(player, reason)`, `teleport(player, x, y, z, yaw, pitch)`, `set-game-mode(player, mode)`, `set-abilities(player, abilities)`.
- A host contract `host:settings/read`: a plugin reads the `settings` table of its own config table, `[plugins."<id>".settings]`. Values are strings, numbers and booleans, read as text. A plugin cannot read another plugin's settings.
- The edge keeps what the client sent in configuration (the brand, the channels of `minecraft:register`, the client information packet) and updates the client information when the client sends it again in play.
- The edge measures the round trip of each keep-alive and keeps the last one.
- The SDK: methods on `Ctx` for each function, behind the world plugin feature, and the permissions in `cargo orewyn build`'s import check.
- Skills: `orewyn-game-logic` teaches the new methods and permissions.

Out of scope:

- Everything in the table above that does not belong to this milestone.
- Validating any position. A setback is the plugin's decision; the host only moves the player and waits for the client's teleport confirmation.
- Server-side physics after a game mode change: a survival player in the void falls on the client only.

## Rules

- A kick ends the play state with the reason as plain text and drops the player at the end of the tick, like a disconnect. The kick of a stale handle is an error.
- A teleport sends the position packet with a new teleport ID. Until the client confirms that ID, the edge drops move packets from the client, so a setback cannot be undone by moves that were in flight. The kernel's position of the player is the teleport target from the tick it applies.
- `set-game-mode` changes the tab list entry and sends the game event; it also sets the abilities of that game mode, the vanilla way. `set-abilities` changes the flags and speeds afterwards.
- The edge updates `flying` when the client sends its abilities packet.
- Every function of `read` may be called in decide; the `manage` functions may not.
- A region copy cannot reach a player of another region, as with every host contract.

## Testing

Integration tests assert what a client observes:

- A plugin kicks a player at join: the client sees a play disconnect with the reason.
- A plugin teleports a player: the client sees the position packet, confirms it, and move packets sent before the confirmation do not change the position the kernel reports.
- A plugin sets creative mode: the client sees the game event and the abilities.
- A client with brand `vanilla`, two channels and locale `en_gb` joins: a plugin reads those values.
- A plugin reads a latency after the first keep-alive.
- A plugin reads its settings; another plugin's settings are not visible to it.

## Docs and decisions

- `docs/design/plugins.md` (host contracts), `docs/guides/plugins.md` (the permissions table, the settings table), `docs/reference/` via `cargo xtask docs`, `README.md`, `docs/design/roadmap.md` (mark done).
- An ADR for the `host:clients` contract and the setback rule, and one for plugin settings.

## Acceptance criteria

- [x] `cargo xtask check` passes.
- [x] Each function above works at instance, world and region scope.
- [x] The tests above pass.
- [x] Docs, skills and ADRs are updated as listed.

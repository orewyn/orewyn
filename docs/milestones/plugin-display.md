# Milestone: plugin display

This is the prompt for the plugin display milestone. It follows the roadmap entry "Display for plugins". A signboard at the farm gate tells visitors what is on offer: these calls let a plugin show a player things that are not chat.

Status: done on 2026-12-21. Runs beside the overworld milestone, after the player control milestone. Built: styled messages, the action bar, titles, boss bars, the sidebar, teams and particles ([ADR-0094](../adr/ADR-0094-host-display.md)). Raised by the SDK helper library (`cooper`), which the owner asked for on 2026-12-21.

---

You are a senior Rust engineer. You build the plugin display milestone of orewyn, on top of the player control milestone. Read `AGENTS.md`, `docs/design/`, the skills in `skills/` and the earlier milestone prompts first. The rules, checks and principles of earlier milestones still apply.

Goal: a plugin shows a player styled text, an action bar, a title, a boss bar, a sidebar and particles, and puts players in teams, through host contracts that the SDK and `cooper` wrap.

## Where each `cooper` need goes

| Need | Milestone |
|---|---|
| Styled text (the SDK's `Text`) in system messages | plugin display |
| Action bar, title and subtitle, boss bars | plugin display |
| Sidebar objectives and teams, for each player | plugin display |
| Particles: type, position, count, spread, for one player or the players near a point | plugin display; particles with options (dust colour, block) come with the particle registry data |
| Set blocks in bounded batches | breaking and placing, with the block-behaviour contract |
| Open an inventory and click events, for menus | inventories |
| Display entities, for holograms | entities, with entity tracking |

## Scope

- A host contract package `host:display`, needing `host:display/write`: `message(player, text)`, `action-bar(player, text)`, `title(player, title, subtitle, fade-in, stay, fade-out)`, `boss-bar` add, change and remove, `sidebar` set and clear, `team` join and leave, `particle(player, name, position, count, spread)`. Text crosses the contract in the SDK's span encoding.
- The SDK wraps each call on `Ctx`; `cooper` builds on them.
- Rules: every call is queued and applied after the plugin calls of a tick, like `host:players/message`. A boss bar, sidebar or team belongs to the plugin that made it and goes when the plugin unloads or the player leaves.

## Testing

Integration tests assert what a test client sees for each call, at instance, world and region scope.

## Docs and decisions

`docs/design/plugins.md`, `docs/guides/plugins.md`, `docs/reference/`, the skills (`orewyn-game-logic`), an ADR for the contract and the ownership rule.

## Acceptance criteria

- [x] `cargo xtask check` passes.
- [x] Each call is seen by a test client.
- [x] Docs, skills and ADRs are updated as listed.

# Milestone: temporary worlds

This is the prompt for the temporary worlds milestone. It follows the roadmap entry "Temporary worlds and templates (Anvil)". A cutting is a piece of one plant that grows into a new plant just like it: a temporary world grows from a template, and many can grow from one.

Status: done. Planned and built on 2026-12-21.

---

You are a senior Rust engineer. You build the temporary worlds milestone of orewyn, on top of the overworld milestone. Read `AGENTS.md`, `docs/design/`, the skills in `skills/` and the earlier milestone prompts first. The rules, checks and principles of earlier milestones still apply. This prompt adds to them and does not repeat them.

Goal: a minigame plugin creates a temporary world from a template (an Anvil world made in vanilla or in orewyn), plays a match in it and throws it away. A hundred copies of one template cost little more memory than one, a copy starts within one tick of the request, and a copy never writes to the template.

Project context:

- The world plugins milestone built temporary worlds: a plugin with `host:worlds/manage` creates and unloads them, and the `example:lobby` and `example:matches` plugins use them. They are void worlds.
- The overworld milestone built the chunk model, `orewyn:world-storage/api` and `vanilla:anvil`. A world with no `storage` keeps its chunks in memory only.
- Polar and Slime (the world formats milestones) are formats made for minigame templates. This milestone does the same job with Anvil, so that the template contract exists before them and they only add formats.

## Can start

- After track A (loading and the client) and track C (Anvil) of the overworld milestone. It does not need tracks B, D or E: its tests use small template worlds made with `example:flat` and saved by `vanilla:anvil`. It can run in parallel with the Nether, End and world upgrades milestones.

## Scope

In scope:

- Templates: a named, read-only world source, declared in config, loaded once.
- Creating a temporary world from a template, with an optional generator for chunks outside the template.
- Copy-on-write chunks: a copy shares the template's chunk data until it changes a chunk.
- Resetting a temporary world to its template.
- Saving a temporary world as a new template, by an admin or a plugin with permission.
- The contract changes in `host:worlds/manage` and the SDK, and the lobby example on templates.

Out of scope:

- Block changes by players (the breaking and placing milestone). In this milestone a copy's chunks change only through a plugin that writes blocks, through `host:blocks/write`, a batch of block states set at the end of the tick. The block editing of the blocks and players milestones landed first, so this milestone uses it and adds no write path of its own.
- Polar, Slime and Linear (the world formats milestones).
- Entities in templates (the entities milestone). The entity files of a template are ignored. Since the entities milestone the copies hold the placed ones ([ADR-0262](../adr/ADR-0262-placed-entities-live-in-their-chunk.md)).

## Templates

```toml
[templates."example:arena"]
storage  = "vanilla:anvil"
path     = "templates/arena"
preload  = true             # load every chunk at start; default false: load on first use
```

- A template is read through `orewyn:world-storage/api` with a read-only flag; a storage provider that cannot open read-only refuses it.
- A template has a size limit (`templates.max-chunks`, default 4,096). A template over the limit stops the start, with its size and the limit.
- With `preload = false` a chunk loads from the template on first use by any copy, and stays shared.
- `ponytail:` templates are loaded at start and stay until shutdown. Upgrade path: unload a template that no copy uses after a delay.

## Temporary worlds from templates

- `host:worlds/manage` `create-world` gains `template: option<string>`, `generator: option<string>` and `seed: option<seed>`. Without a template it behaves as today.
- A chunk of a copy comes from its own changes, then the template, then the generator. Without a generator, a chunk outside the template is empty (void).
- A copy is ready at the end of the tick that created it, as today. Chunks load as players see them, as in the overworld milestone.
- A copy's changed chunks live in memory. A copy never saves, unless it is saved as a template.
- `reset-world(world)`: drops the copy's changes, sends the players in it the template's chunks again, and raises `orewyn:world/reset`.
- `save-template(world, id, path)`: writes the copy's current chunks as a new Anvil template, as a pool job; needs `host:templates/write`. The new template can be used after the save ends.
- The worlds limit (`worlds.max`) and the copy limit of the world plugins milestone still apply.

## Copy-on-write

- A template chunk is immutable and shared by reference count. A write to a copy's chunk copies only that chunk, the first time.
- Memory per copy: the changed chunks, plus a fixed cost per loaded chunk view. Measure and record both.
- The edge sends a shared chunk's packet bytes once per template chunk and reuses them for every copy until the copy changes it. `ponytail:` the cache is per template chunk, not per light state. Upgrade path: none needed until light updates in the breaking and placing milestone.

## Testing

Integration tests assert what a client observes.

- A plugin creates a world from a template; a test client moved into it sees the template's blocks.
- A plugin writes blocks in a copy; a client in that copy sees them, and a client in a second copy of the same template does not.
- `reset-world` puts the template's blocks back for the client in the world, and raises the event.
- A copy with a generator shows generated chunks outside the template; one without shows void.
- The template's files on disk have the same bytes before and after a run with writes.
- `save-template`, then a new copy from the saved template, shows the written blocks.
- A template over the size limit, a missing template and a write without permission each fail with the reason.
- The lobby example creates its matches from a template, and its existing tests pass.

## Benchmarks

- `world-template-copies`: 1 to 256 copies of a 1,024-chunk template, each with one player who writes 100 blocks. Stressors: copies. Curves: memory linear in changed chunks, not in template size; creation time flat per copy.

## Docs and decisions

- Update `docs/design/worlds.md` (templates and copy-on-write), `docs/guides/worlds.md` (templates and copies), `docs/guides/plugins.md` (the new permissions), `README.md`, `docs/design/roadmap.md` (mark done when it is), `cargo xtask docs`.
- Update `docs/glossary.md`: template, copy (of a template).
- Skills: `orewyn-game-logic` covers `create-world` with a template, `reset-world`, `host:blocks/write`; `orewyn-scopes` covers a world-scope plugin in many copies of one template.
- An ADR for each decision. At least: templates in config, copy-on-write chunks, the shared packet cache.

## Acceptance criteria

- [ ] `cargo xtask check` passes.
- [ ] A plugin creates, plays in, resets and unloads worlds from a template; clients see the right blocks in each copy.
- [ ] A template is never written. 256 copies of one template stay within the memory curve.
- [ ] The lobby example uses templates.
- [ ] Docs, skills, ADRs and the glossary are updated as listed.

## How to work and report

1. ADRs. Templates in config, read-only storage.
2. Copy-on-write chunks and `create-world` with a template.
3. `host:blocks/write`, `reset-world`, `save-template`.
4. The shared packet cache. Benchmarks.
5. The lobby example, docs and skills.

Push each step to `main` as conventional commits; each commit passes `cargo xtask check`. Ask before you change the scope or the acceptance criteria. Report as in the overworld milestone.

## Decisions on the planning questions

The planner made these choices on 2026-12-21; each stands unless the owner changes it.

1. A template test needs a change that one copy sees and another does not: it uses `host:blocks/write` of the blocks and players milestones.
2. Templates are declared by the admin in config, not created freely by plugins, so an admin knows what is loaded and how big it is. `save-template` needs its own permission.

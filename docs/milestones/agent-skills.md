# Milestone: agent skills

The skills that this milestone built have since left this repository ([ADR-2674](../adr/ADR-2674-no-agent-skills-git-hooks-or-claude-scripts.md)).

This is the prompt for the agent skills milestone. It follows the roadmap entry "Agent skills for building plugins". A gardener's almanac says what to plant, when and how, and a new edition comes out every year: the skills say how to build an Orewyn plugin, and they change with every release of the SDK.

---

You are a senior Rust engineer. You build the agent skills milestone of Orewyn, on top of the Rust SDK milestone. Read `AGENTS.md`, `docs/design/` and the earlier milestone prompts first. The rules, checks and principles of earlier milestones still apply. This prompt adds to them and does not repeat them.

Goal: an agent that helps a developer build an Orewyn plugin gets it right the first time. It picks the right kind of plugin, starts from the right template, writes handlers, contracts, scope-safe state and tests that pass, and it never uses an API, manifest key or command that does not exist. The skills that teach it this cannot fall behind the SDK: a check fails the commit when they do.

Project context:

- The earlier milestones are done: the edge, the plugin host at instance, world and region scope, the event pipeline, the benchmark tool and replay, parallel ticks, hot reload, and the Rust SDK preview (`orewyn-sdk`, `orewyn-sdk-macros`, `orewyn-sdk-test`, `cargo-orewyn`, three templates, the SDK guides).
- A skill is a folder with a `SKILL.md` file (YAML front matter with `name` and `description`, then Markdown instructions) and optional files beside it. Claude Code reads skills from `.claude/skills/<name>/`; other agents read them from `.agent/skills/<name>/`. The agent loads a skill when its description matches the task.
- [ADR-0009](../adr/ADR-0009-agent-setup.md) says custom skills are added only when a task repeats three times. Building a plugin repeats for every plugin author, so this milestone adds them. Record this in an ADR that amends ADR-0009.
- The owner's requirements, from 2026-12-21: skills live in a top-level `skills/` folder, with a symlink for each skill in `.agent/skills/` and in `.claude/skills/`; as the SDK and everything else develops, so do the skills; a plugin can be a foundation and an extension at the same time, and can cover several foundations.
- The SDK is a preview until the API freeze. The skills are too. Say so in every skill.

## Scope

In scope:

- The skills in `skills/`, listed below, and their symlinks.
- A plugin that is a foundation and an extension at once, and a plugin that provides several engine contracts: the manifest change, the host checks, a template and the skills that teach it.
- The drift check: `cargo xtask skills` and its place in `cargo xtask check`.
- The update rule: every later milestone updates the skills in the same push as the change that affects them.
- Skills for plugin authors outside this repository: `cargo orewyn new` installs them into the new crate, and `cargo orewyn skills` updates them.

Out of scope:

- Skills for work on Orewyn itself (the edge, the kernel, codegen). Only plugin building. A skill for maintaining the skills is the one exception (see Skills).
- New events, host contracts or host services. The skills teach what the earlier milestones built. The only host change is the plugin kind (see Foundation and extension in one plugin).
- Real engine contracts. The first one (world generation) comes in the overworld milestone. This milestone uses test engine contracts.
- Publishing skills to a marketplace or plugin registry. Ask the owner first: it cannot be taken back.
- Skills for other agents' formats beyond the `SKILL.md` layout (for example Cursor rules). The symlinks are the only per-tool part.
- Measuring skill quality with model evaluations in `cargo xtask check`. The check must be deterministic and run without network access. Model runs are a manual check (see Testing).

## Skills

Each skill is one folder in `skills/`. Names are kebab-case and start with `orewyn-`.

| Skill | Use it when | Teaches |
|---|---|---|
| `orewyn-plugin-start` | Starting a plugin, or deciding what it is | Foundation, extension or both; one ID or several IDs in one crate; the template to pick; `cargo orewyn new`; the manifest's first keys; IDs and parent IDs |
| `orewyn-game-logic` | Adding game logic | Event handlers, decision kinds by merge rule, bands, queries, columns, write grants, shared components, the command buffer, `text!` |
| `orewyn-provider` | Implementing an engine contract | Providing one or several engine contracts from one plugin, exclusive and shared contracts, default worlds, why the SDK builds WebAssembly only, and how a foundation and its extension logic share state |
| `orewyn-contracts` | Defining, providing or calling a contract | Plugin-defined WIT, `orewyn::contract!`, versions, `requires` and `optional`, handling "unavailable" and "busy", routable functions at world scope |
| `orewyn-scopes` | Making a plugin world-safe or region-safe | `[scaling] safe`, state keyed by world or region, the message bus, merge and split hooks, and how to read a harness scope failure |
| `orewyn-reload` | Keeping state across a reload or a trap | Save and restore hooks, component versions, migrations, periodic saves |
| `orewyn-testing` | Writing or debugging plugin tests | Scenarios, observations, `.at_every_declared_scope()`, `.reload_at()`, replays, `cargo orewyn test --replay` |
| `orewyn-skills-maintain` | Changing the SDK, `cargo-orewyn`, templates, WIT, the manifest or the SDK guides | Which skills a change touches, how to update them, and how to pass `cargo xtask skills` |

Each skill folder holds:

- `SKILL.md`: front matter with `name` (equal to the folder name) and `description` (one sentence on when to use it, at most 1024 characters, no angle brackets), then the steps. The first line of the body is "Preview: this API can still change." At most 300 lines.
- `sources.toml`: the files and globs the skill teaches from, and their fingerprint (see Drift check).
- `examples/`: one worked plugin that follows the skill's steps exactly. It builds with `cargo orewyn build` and passes `cargo orewyn test`. `orewyn-skills-maintain` has no example.
- `reference/` (optional): longer detail that `SKILL.md` links to, so the agent reads it only when needed.

Rules:

- A skill is a procedure, not a second copy of the docs. It says what to do, in order, and links the SDK guide, the design doc or the generated reference for the why. The design docs and SDK guides stay the source of truth (DRY). A fact in a skill that the docs also state must match them; the drift check catches a mismatch through the fingerprints.
- Every Rust block in a skill compiles. Every TOML block that is a manifest parses with `orewyn-plugin`'s parser. Every shell line that starts with `cargo orewyn` uses a subcommand and flags that exist.
- Every `orewyn::` path, attribute and macro in a skill exists in `orewyn-sdk`. Every event ID and contract ID exists in `wit/` or in the skill's own example WIT. Every relative link resolves.
- A skill names what it does not cover and which skill does.
- Skills follow the repository's style rules for docs: plain English, short sentences, "instance" or "cluster", never "server".

Symlinks:

- `.claude/skills/<name>` and `.agent/skills/<name>` are relative symlinks to `../../skills/<name>`, one for each skill. No other entries live in those two folders.
- `ponytail:` Windows checkouts need `core.symlinks=true` and developer mode for git to create the links. Upgrade path: if a contributor on Windows cannot use them, `cargo xtask skills --materialize` copies the folders instead, and the check accepts copies that are byte-equal to `skills/`. Do not build it until someone needs it.

## Foundation and extension in one plugin

Today a manifest has `kind = "foundation"` or `kind = "extension"`, and the design says a plugin is one or the other. The owner wants a plugin that is both, and one that covers several foundations. This milestone makes this real.

Manifest:

```toml
[[plugin]]
id      = "acme:physics"
version = "0.1.0"
kind    = ["foundation", "extension"]

[provides]
"test:engine-motion/api"    = "1.0"
"test:engine-collision/api" = "1.0"
"acme:physics/api"          = "0.1"

[events."orewyn:world/player-entered"]
```

- `kind` takes a string or a list of `foundation` and `extension`. A string means a list of one, so every existing manifest still parses unchanged. An empty list or a repeated entry is an error.
- A plugin with `foundation` in its kind must provide at least one engine contract. One that provides an engine contract must have `foundation` in its kind. A plugin can provide any number of engine contracts, and other contracts beside them.
- A plugin with `extension` in its kind can do what an extension does today.
- Default worlds: a plugin with `foundation` in its kind and no `worlds` setting runs in all worlds, as a foundation does today. The engine contract must be there wherever the engine runs.
- Native code: a plugin with `extension` in its kind is always WebAssembly. Only a plugin whose kind is `foundation` alone can be native.
- Each engine contract keeps its own exclusive or shared setting. An exclusive engine contract with two providers stops the start, as any exclusive contract does today, and the message names both plugins and the contract.
- Disabling a plugin that provides several engine contracts disables all of them. Its hard dependents are disabled as today.

Engine contracts:

- An engine contract is a contract that the core defines and a foundation implements. This milestone marks it in WIT with the doc line `orewyn:contract engine`, beside the existing `exclusive` or `shared` mark (`/// orewyn:contract engine exclusive`). The contract generator records the mark in `ContractInfo`, as it records the routable mark.
- Only WIT in the repository's `wit/` folder can carry the mark. The SDK's contract generator refuses it in a plugin's own WIT, because a plugin cannot define an engine contract.
- Test engine contracts for this milestone: `test:engine-motion/api` (exclusive) and `test:engine-collision/api` (shared), in `wit/deps/`. The overworld milestone adds the first real one.

Template:

- A fourth template, `templates/foundation`: one plugin with `kind = ["foundation", "extension"]` that provides both test engine contracts and handles one event, with a harness test that calls each contract and observes the event result at every declared scope. `cargo orewyn new --template foundation` offers it.
- The skills teach when to use one ID with both kinds and when to use several IDs in one crate. One ID: the foundation part and the game logic share state and are always on together. Several IDs under one parent: an admin should be able to turn the game logic off and keep the engine. Both are valid; the skill says which to pick and why.

This is a manifest and host change. The owner asked for it and confirmed the design on 2026-12-21 (see Decisions on the planning questions). Record it in an ADR, and update `docs/design/plugins.md` and `docs/glossary.md` ("A plugin is a foundation, an extension, or both").

## Skills for plugin authors

Most plugins live in their own repositories, not in Orewyn's. A skill that only exists in Orewyn's repository helps nobody there.

- `cargo orewyn new` copies the skills into the new crate: `skills/<name>/` for each skill, and the same symlinks in `.claude/skills/` and `.agent/skills/`. It skips `orewyn-skills-maintain`, which is for work on Orewyn. `--no-skills` leaves them out.
- The copy is pinned to the same Orewyn `rev` as the crate's SDK dependency. `skills/.orewyn-rev` records it.
- Relative links to Orewyn's docs are rewritten on copy to `https://github.com/orewyn/orewyn/blob/<rev>/docs/...`, so they resolve outside the repository and match the SDK version.
- `cargo orewyn skills` updates the copied skills to the `rev` of the crate's current SDK dependency. It replaces only the skill folders it installed (the names in Orewyn's `skills/` folder) and never touches a skill the developer added. It prints which skills changed.
- `cargo orewyn build` warns, and does not fail, when `skills/.orewyn-rev` differs from the SDK's `rev`. The warning names `cargo orewyn skills` as the fix.
- No network access beyond what cargo already does: the skills come from the SDK's git checkout in cargo's cache. `ponytail:` the skills ship inside the `cargo-orewyn` crate's source. Upgrade path: when the SDK is published (after the API freeze), they ship in the published crate.

## Drift check

The skills must change when the SDK, `cargo-orewyn`, the templates, the manifest, the WIT contracts or the SDK guides change. A new command, `cargo xtask skills`, checks it. `cargo xtask check` runs it.

Checks (all deterministic, no network):

1. Layout: each `skills/<name>/` has a `SKILL.md` whose `name` equals the folder name, a valid `description`, the preview line, at most 300 lines, and a `sources.toml`. The two symlink folders hold exactly one correct link for each skill.
2. Names in the text: every `orewyn::` path, attribute and macro resolves against `orewyn-sdk` (the check writes one Rust file that `use`s each path and builds it); every manifest key in a TOML block exists in `orewyn-plugin`'s manifest; every `cargo orewyn` subcommand and flag exists in `cargo-orewyn`'s argument parser; every event and contract ID exists; every relative link resolves.
3. Code: every Rust block compiles, with the code-block check of the Rust SDK milestone, and every manifest block parses.
4. Coverage: every public module of `orewyn-sdk`, every public item of the `orewyn-sdk-test` prelude, every top-level manifest key, every `cargo orewyn` subcommand, every template and every SDK guide is named in at least one skill. A new SDK module, key, command or template fails the check until a skill covers it. An item can be listed in `skills/uncovered.toml` with the reason, for an item that a plugin author never needs; the list starts empty.
5. Fingerprints: `sources.toml` lists the files and globs the skill teaches from, and a stable hash of their contents ([ADR-0054](../adr/ADR-0054-the-stable-hash.md)). When a source changes and the fingerprint does not, the check fails and names the skill, the files that changed and `cargo xtask skills --accept <name>`. `--accept` updates the fingerprint only; the person or agent running it confirms that they read the skill against the change.
6. Examples: each skill's example builds with `cargo orewyn build` and passes `cargo orewyn test` (not `--fast`).
7. Install: `cargo orewyn new` into a temporary folder installs every skill except `orewyn-skills-maintain`, with working symlinks, a `.orewyn-rev` and absolute doc links that point at the given `rev` (not `--fast`).

Rules:

- A failure message names the skill, the file and line, what is wrong and the command that fixes it, as every check in `cargo xtask check` does.
- `ponytail:` the fingerprint only proves that someone looked, not that the skill is right. Checks 2 to 4 and 6 prove the rest. Upgrade path: if fingerprints get accepted without a real review, the manual skill evaluation (see Testing) moves to a scheduled run.
- The check reads the same sources as `cargo xtask docs`. It does not parse Rust by hand when the compiler can answer.

## The update rule

The skills change in the same push as the change that affects them, for every later milestone.

- `AGENTS.md`, Rules: "A change to the SDK, `cargo-orewyn`, the templates, the manifest, WIT contracts or the SDK guides updates the affected skills in the same commit. `cargo xtask skills` names them."
- `AGENTS.md`, Definition of done: add "5. Skills match the change (`cargo xtask skills` passes)." The check makes it hold.
- `AGENTS.md`, Project map: add `skills` and the two symlink folders. Commands: add `cargo xtask skills` and `--accept`.
- The milestone prompt format: from the overworld milestone on, each milestone prompt has a "Skills" line under Docs and decisions that names the skills it adds or changes, or says "none". Add this to the milestone section of `docs/README.md`, and add the line to this prompt's own Docs and decisions.
- Each milestone report lists the skills it changed and the fingerprints it accepted.
- A new kind of plugin work that the skills do not cover (for example, the first real engine contract in the overworld milestone, the job API, the Java SDK in the Java SDK milestone) adds a skill or a section in the milestone that builds it.

## Decisions on the planning questions

The owner gave the requirements on 2026-12-21. The planner made these choices; each stands unless the owner changes it.

1. Foundation and extension in one plugin: one plugin ID whose `kind` is a list, as the owner described it. The owner confirmed this on 2026-12-21. The skills still teach the other layout, several IDs under one parent in one crate, for when an admin must be able to turn the game logic off and keep the engine.
2. The symlink folder for other agents is `.agent/skills/`, as the owner wrote it. Some tools read `.agents/skills/` instead. Do not add a second folder without asking.
3. Skills are installed into plugin crates by `cargo orewyn new`, because most plugins live outside this repository. Without it, the skills help only work on the test plugins and templates in this repository.
4. The drift check uses fingerprints plus name, code and coverage checks, not a model run. `cargo xtask check` must be deterministic and work offline ([ADR-0013](../adr/ADR-0013-pre-commit-checks-instead-of-ci.md)).
5. Skill names start with `orewyn-` so that they do not clash with a plugin author's own skills after `cargo orewyn new` installs them.

## Crates and layout

New paths. Adding top-level `skills/`, `.agent/` and `templates/foundation` is a layout change; the owner asked for `skills/` and the symlinks on 2026-12-21. Record it in an ADR. No new crate.

| Path | Purpose |
|---|---|
| `skills/<name>/` | The skills, the source of truth |
| `skills/uncovered.toml` | SDK items that no skill needs to cover, each with a reason |
| `.claude/skills/<name>` | Symlink to `../../skills/<name>` |
| `.agent/skills/<name>` | Symlink to `../../skills/<name>` |
| `templates/foundation` | The foundation-and-extension template |
| `wit/deps/test-engine-motion`, `wit/deps/test-engine-collision` | Test engine contracts |
| `crates/orewyn/src/bin/xtask/skills/` | The drift check |

The skill examples live in `skills/<name>/examples/`, outside the workspace, like `templates/` and `plugins/`.

## Deterministic checks

Add these to `cargo xtask check` (not `--fast` where noted):

- `cargo xtask skills` checks 1 to 5.
- Checks 6 and 7 (not `--fast`).
- `templates/foundation` builds and passes its tests at every declared scope (not `--fast`), with the other templates.
- A manifest whose kind includes `foundation` provides at least one engine contract, and a manifest that provides one includes `foundation`: checked at parse time in `orewyn-plugin`, so the host and `cargo orewyn build` refuse both with the same message.
- A plugin's own WIT with the `engine` mark fails `cargo orewyn build`.

## Testing

Integration tests (most) assert what a developer, an admin or an agent observes.

Foundation and extension in one plugin:

- A plugin with `kind = ["foundation", "extension"]` that provides both test engine contracts loads; a caller of each contract gets its result; its event decision reaches a test client.
- Without a `worlds` setting it runs in every world; with one, only there.
- `kind = []`, `kind = ["extension", "extension"]`, `foundation` with no engine contract, and an engine contract without `foundation` each fail at load with the plugin ID and the reason.
- A native plugin with `extension` in its kind is refused.
- Two plugins that both provide the exclusive test engine contract stop the start; the message names both.
- Disabling the plugin makes both engine contracts unavailable to their callers, and disables a hard dependent.
- Every manifest in `plugins/`, `templates/` and the test fixtures parses unchanged (string kind).

Drift check (each a fixture under `xtask` tests that the check must fail, with the expected message):

- A skill names an `orewyn::` path that does not exist.
- A skill's Rust block does not compile; a manifest block has an unknown key.
- A skill uses a `cargo orewyn` flag that does not exist.
- A skill links a file that does not exist.
- A new public module in a copy of `orewyn-sdk` that no skill names.
- A source file changes and the fingerprint does not; `--accept` then passes.
- A symlink is missing, dangling, absolute, or points at the wrong skill; an extra entry sits in `.claude/skills/`.
- `SKILL.md` front matter with a `name` that differs from its folder, or a description over 1024 characters.

`cargo orewyn`:

- `new` with each template installs the skills; the links in `.claude/skills/` and `.agent/skills/` resolve; doc links point at the pinned `rev`. `--no-skills` installs none.
- `skills` after a `rev` change updates the installed skills, leaves a developer's own skill alone and prints the changed names.
- `build` warns when `.orewyn-rev` differs from the SDK's `rev`.

Property tests:

- `kind` parsing: for any list of kinds, the parser accepts exactly the non-empty lists without repeats, and a string parses the same as a list of one.

Manual check, the skill evaluation: in a clean temporary folder with only `cargo-orewyn` installed, give a coding agent (Claude Code, and one other agent that reads `.agent/skills/`) each of these tasks with no other help. Record for each run whether the skill loaded, whether the result built and passed `cargo orewyn test` on the first try, and every wrong API, key or command it used:

1. "Make a plugin that sets the MOTD to the number of players online."
2. "Make a plugin that keeps a kill count per world and is world-safe."
3. "Make a plugin that provides both test engine contracts and also greets players when they join."
4. "Split that plugin so an admin can turn off the greeting and keep the engine."
5. "Add a contract to that plugin and call it from a second plugin that handles unavailable."
6. "My scope test fails with 'the declaration is wrong'. Fix it." (with the broken example from the Rust SDK milestone)

Pass: every run loads the right skill, and five of six build and pass on the first try. Fix the skill for each failure, and record the fix.

## Docs and decisions

- Update `docs/design/plugins.md`: the plugin kind, engine contracts and the mark, and a section on the skills.
- Update `docs/glossary.md`: plugin (foundation, extension or both), engine contract, skill.
- Update `docs/design/roadmap.md` to mark this milestone done when it is.
- Add `docs/guides/sdk/skills.md`: what the skills are, how `cargo orewyn new` installs them, how to update them, how to add your own beside them. It starts with the preview line.
- Update `docs/guides/sdk/concepts.md` and `getting-started.md` for the plugin kind and the installed skills.
- Update `AGENTS.md`, `CLAUDE.md` (the skills are in `.claude/skills/`) and `docs/README.md` as listed in The update rule.
- Skills: this milestone adds all eight skills.
- An ADR for each decision. At least: skills in `skills/` with symlinks (amends ADR-0009), the plugin kind as a list and engine contracts, the engine mark in WIT, the `foundation` template, installing skills with `cargo orewyn new`, the drift check and fingerprints, and the update rule.

## Acceptance criteria

This milestone is done when all of these are true:

- [ ] `cargo xtask check` passes, with `cargo xtask skills` and the new checks.
- [ ] The eight skills exist in `skills/`, each with a valid `SKILL.md`, `sources.toml`, and an example that builds and passes its tests.
- [ ] `.claude/skills/` and `.agent/skills/` hold one relative symlink for each skill and nothing else.
- [ ] A plugin can be a foundation and an extension at once, and can provide several engine contracts; the host enforces the kind rules.
- [ ] `templates/foundation` works with `cargo orewyn new`, `build` and `test`.
- [ ] `cargo orewyn new` installs the skills with working links and pinned doc links; `cargo orewyn skills` updates them.
- [ ] The drift check fails on each fixture in Testing, with a message that names the fix.
- [ ] `AGENTS.md` carries the update rule and the new definition of done item.
- [ ] The manual skill evaluation passes, and its results are recorded.
- [ ] Docs, ADRs and the glossary are updated as listed.

## How to work and report

Work in this order. Make each step work end to end before the next. Push each step to `main` as conventional commits; each commit passes `cargo xtask check`.

1. ADRs. `skills/` with one skill (`orewyn-plugin-start`), its symlinks, and `cargo xtask skills` checks 1 and 2.
2. Checks 3 to 5. The update rule in `AGENTS.md`.
3. The plugin kind as a list, engine contracts and the mark, the test engine contracts, with their tests.
4. `templates/foundation`.
5. The other seven skills, each with its example (check 6).
6. `cargo orewyn new` installs skills, `cargo orewyn skills`, the rev warning (check 7).
7. The guides and the rest of the docs.
8. The manual skill evaluation, then fixes.

Ask before you change the scope, the acceptance criteria, the layout above, or the host's behaviour beyond the plugin kind. If ponytail challenges a requirement, record the challenge in the report and keep the requirement.

At the end, report: what works with test results; each acceptance criterion done or not; each change from this prompt with its reason; problems, failed approaches and open questions; the skills and the fingerprints each step accepted; the results of the manual skill evaluation and each fix it led to.

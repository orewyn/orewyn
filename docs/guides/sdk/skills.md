# Agent skills

Preview: this API changes before 0.7.3.

orewyn ships skills that teach a coding agent to build a plugin: which kind, which template, handlers, contracts, scope-safe state, reload and tests. A skill is a folder with a `SKILL.md`. Claude Code reads `.claude/skills/<name>/`; other agents read `.agent/skills/<name>/`. The agent loads a skill when its description matches the task.

| Skill | Use it when |
|---|---|
| `orewyn-plugin-start` | starting a plugin or deciding what it is |
| `orewyn-extension` | adding game logic |
| `orewyn-foundation` | implementing engine contracts |
| `orewyn-generator` | writing a world generator |
| `orewyn-contracts` | defining, providing or calling a contract |
| `orewyn-scopes` | making a plugin world-safe or region-safe |
| `orewyn-reload` | keeping state across a reload or a trap |
| `orewyn-testing` | writing or debugging tests |
| `orewyn-mob` | making a mob of your own |
| `orewyn-skills-maintain` | changing orewyn itself (only in orewyn's repository) |

## In your own repository

`cargo orewyn new` copies the skills into the new crate: `skills/<name>/`, plus a link in `.claude/skills/` and in `.agent/skills/`. `--no-skills` leaves them out. The copy is pinned to the orewyn revision of your SDK dependency (`skills/.orewyn-rev`), and its links to orewyn's docs point at that revision.

When you change the SDK revision, run:

```sh
cargo orewyn skills
```

It replaces only the skills it installed and prints which changed. A skill that you add beside them is never touched. `cargo orewyn build` warns when the skills are for another revision.

To add your own skill, make `skills/<your-name>/SKILL.md` and link it in `.claude/skills/` and `.agent/skills/`. Do not start the name with `orewyn-`.

## In orewyn's repository

Every change to the SDK, `cargo-orewyn`, the templates, the manifest, the WIT contracts or these guides updates the affected skills in the same commit. `cargo xtask skills` checks the names, the code blocks, the coverage and the fingerprints of each skill; `orewyn-skills-maintain` says how to pass it ([ADR 0100](../../adr/0100-the-skills-drift-check.md)).

## Evaluate the skills

The milestone [0.0.9](../../milestones/0.0.9.md) has a manual check: six tasks, each given to a coding agent with no other help. `cargo xtask skill-eval` prepares and scores a run ([ADR 0153](../../adr/0153-the-skill-evaluation-kit.md)). Run it from a checkout of orewyn, with a folder outside the checkout for each run:

```sh
cargo xtask skill-eval list                      # the six tasks
cargo xtask skill-eval setup 1 /tmp/eval/task-1  # PROMPT.md and the starting project in plugin/
# start the agent in /tmp/eval/task-1/plugin and give it the text of PROMPT.md
cargo xtask skill-eval check 1 /tmp/eval/task-1  # PASS or FAIL for each criterion
```

| Task | Starting project | What `check` asks, besides `cargo orewyn test` |
|---|---|---|
| 1 | `extension` | the MOTD is set on the server list ping and a test reads it; a hidden test expects the number of 5 and of 7 players in it |
| 2 | `extension` | a plugin declares the world scope and a test runs at every declared scope (not that the count is right) |
| 3 | `extension` | one plugin of both kinds provides both engine contracts and handles a join (not that it greets) |
| 4 | `foundation` | the plugin with the engine contracts handles no join, and another plugin ID does |
| 5 | `foundation` | a contract of the plugin's own is `optional` for another plugin (not that the call is handled) |
| 6 | the broken example | the scope test is unchanged and passes |

For each run, record by hand whether the right skill loaded, whether `check` passed at the first attempt, and every wrong API, key or command that the agent used. A passing score does not replace reading the solution. The runs with agents have not been done yet.

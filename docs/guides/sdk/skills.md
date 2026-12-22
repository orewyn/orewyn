# Agent skills

Preview: this API changes before 0.7.3.

Loam ships skills that teach a coding agent to build a plugin: which kind, which template, handlers, contracts, scope-safe state, reload and tests. A skill is a folder with a `SKILL.md`. Claude Code reads `.claude/skills/<name>/`; other agents read `.agent/skills/<name>/`. The agent loads a skill when its description matches the task.

| Skill | Use it when |
|---|---|
| `loam-plugin-start` | starting a plugin or deciding what it is |
| `loam-extension` | adding game logic |
| `loam-foundation` | implementing engine contracts |
| `loam-generator` | writing a world generator |
| `loam-contracts` | defining, providing or calling a contract |
| `loam-scopes` | making a plugin world-safe or region-safe |
| `loam-reload` | keeping state across a reload or a trap |
| `loam-testing` | writing or debugging tests |
| `loam-skills-maintain` | changing Loam itself (only in Loam's repository) |

## In your own repository

`cargo loam new` copies the skills into the new crate: `skills/<name>/`, plus a link in `.claude/skills/` and in `.agent/skills/`. `--no-skills` leaves them out. The copy is pinned to the Loam revision of your SDK dependency (`skills/.loam-rev`), and its links to Loam's docs point at that revision.

When you change the SDK revision, run:

```sh
cargo loam skills
```

It replaces only the skills it installed and prints which changed. A skill that you add beside them is never touched. `cargo loam build` warns when the skills are for another revision.

To add your own skill, make `skills/<your-name>/SKILL.md` and link it in `.claude/skills/` and `.agent/skills/`. Do not start the name with `loam-`.

## In Loam's repository

Every change to the SDK, `cargo-loam`, the templates, the manifest, the WIT contracts or these guides updates the affected skills in the same commit. `cargo xtask skills` checks the names, the code blocks, the coverage and the fingerprints of each skill; `loam-skills-maintain` says how to pass it ([ADR 0100](../../adr/0100-the-skills-drift-check.md)).

## Evaluate the skills

The milestone [0.0.9](../../milestones/0.0.9.md) has a manual check: six tasks, each given to a coding agent with no other help. `cargo xtask skill-eval` prepares and scores a run ([ADR 0139](../../adr/0139-the-skill-evaluation-kit.md)). Run it from a checkout of Loam, with a folder outside the checkout for each run:

```sh
cargo xtask skill-eval list                      # the six tasks
cargo xtask skill-eval setup 1 /tmp/eval/task-1  # PROMPT.md and the starting project in plugin/
# start the agent in /tmp/eval/task-1/plugin and give it the text of PROMPT.md
cargo xtask skill-eval check 1 /tmp/eval/task-1  # PASS or FAIL for each criterion
```

| Task | Starting project | What `check` asks, besides `cargo loam test` |
|---|---|---|
| 1 | `extension` | the MOTD is set on the server list ping and a test reads it; a hidden test expects the number of 5 and of 7 players in it |
| 2 | `extension` | a plugin declares the world scope and a test runs at every declared scope (not that the count is right) |
| 3 | `extension` | one plugin of both kinds provides both engine contracts and handles a join (not that it greets) |
| 4 | `foundation` | the plugin with the engine contracts handles no join, and another plugin ID does |
| 5 | `foundation` | a contract of the plugin's own is `optional` for another plugin (not that the call is handled) |
| 6 | the broken example | the scope test is unchanged and passes |

For each run, record by hand whether the right skill loaded, whether `check` passed at the first attempt, and every wrong API, key or command that the agent used. A passing score does not replace reading the solution. The runs with agents have not been done yet.

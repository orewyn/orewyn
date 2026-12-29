# ADR-2674. No agent skills, git hooks or Claude scripts in this repository

## Context

The owner asked to remove the agent skills, which move to a repository of their own later, and with them the git hooks and the scripts for Claude. This replaces [ADR-0077](ADR-0077-skills-in-skills-with-symlinks.md), [ADR-0078](ADR-0078-installing-skills-with-cargo-orewyn-new.md), [ADR-0079](ADR-0079-the-skills-drift-check.md), [ADR-0080](ADR-0080-the-skills-update-rule.md), [ADR-0114](ADR-0114-hooks-install-themselves.md), [ADR-0117](ADR-0117-the-skill-evaluation-kit.md) and [ADR-2566](ADR-2566-a-skill-review-is-a-note-of-its-branch.md).

## Decision

- The repository holds no `skills/`, `.claude/`, `.agent/` or `.githooks/`, and no plugin that runs one of their scripts.
- `cargo orewyn new` installs no skills. `cargo orewyn skills` and `--no-skills` are gone.
- `cargo xtask check` installs nothing and checks no skill. GitHub Actions runs the lints and tests on every pull request, and `cargo xtask commit-msg` on its title.

## Consequences

- Nothing checks a commit before it is pushed. Run `cargo xtask check --changed --fast` by hand, or wait for CI.
- No script stops an agent from running the full check or from merging around the merge queue. `cargo xtask check` still asks for `OREWYN_FULL_CHECK`, and the ruleset of main still guards a merge.
- The skill examples were plugins that CI built and tested. That coverage of the SDK is gone. The files are in the history of git.
- The template [orewyn/template](https://github.com/orewyn/template) still ships hooks and Claude settings, so a `copier update` can bring them back.

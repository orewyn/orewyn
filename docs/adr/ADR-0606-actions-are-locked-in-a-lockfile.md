# ADR-0606. Actions are locked in a lockfile

## Context

A commit pinned in a workflow says nothing about what the action itself uses, nor about the repository behind the name.

## Decision

- Workflows and the actions of this repository name an action by its full version tag.
- `.github/workflows/actions.lock`, written by `gh actions-lock` and never by hand, holds the commit of each action, of what it uses, and the identity of its repository. Every workflow is in it.
- The job `Lint` runs `gh actions-lock --verify`.
- Tools that a workflow downloads stay pinned to a checksum in `install-tool.sh`.

## Consequences

- The runner refuses an action that the lockfile does not name, so a changed `uses:` needs `gh actions-lock` in the same commit.
- Dependabot updates the version and the lockfile together.
- A release tag that moves upstream fails `Lint` until someone has looked at it.

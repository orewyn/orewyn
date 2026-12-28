# ADR-2693. orewyn keeps example plugins and no plugin template

Replaces [ADR-0073](ADR-0073-the-template-set.md) and [ADR-0696](ADR-0696-cargo-orewyn-takes-the-templates-from-its-checkout.md). [ADR-2674](ADR-2674-no-agent-skills-git-hooks-or-claude-scripts.md) already replaced [ADR-0078](ADR-0078-installing-skills-with-cargo-orewyn-new.md).

## Context

The owner decided that orewyn/orewyn holds no `templates/` folder, that a template belongs in orewyn/template, and that `cargo orewyn new` goes. orewyn/template is private, so an author cannot depend on it.

## Decision

- `cargo orewyn new` is removed. `build` and `test` stay.
- The getting started guide shows every file of a small plugin. With access, orewyn/template makes a whole plugin repository.
- The example plugins `motd`, `greeting`, `engines` and `worm` live in `test/plugins/`, and the guides quote them. `cargo xtask examples` builds each one and runs its tests, as part of the full `cargo xtask check`. No CI job of its own runs it: the owner asked to remove the CI job of the templates.

## Consequences

An author without orewyn/template writes the files by hand or copies an example. A pull request does not run the tests of an example, so a change that breaks one is seen by the full check on main.

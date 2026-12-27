# ADR-0695. cargo-orewyn takes the templates from the checkout that built it

## Context

`cargo install` copies only the binary, so an installed `cargo orewyn new` found no `templates/` folder. A new plugin also needs a checkout for its SDK path and its skills ([ADR-0068](ADR-0068-the-sdk-crate-layout-and-the-orewyn-crate-name.md)).

## Decision

- `cargo orewyn new` takes `templates/` from the checkout that built `cargo-orewyn`, as `cargo orewyn test` already takes the vanilla data ([ADR-0481](ADR-0481-the-harness-takes-the-data-folder-from-the-environment.md)).
- `OREWYN_TEMPLATES` names another folder and wins.
- The binary no longer looks for `templates/` in the folders above itself.

## Consequences

The checkout must stay where it was at the install. A binary that moves to another machine needs `OREWYN_TEMPLATES`. Embedding the templates in the binary would not remove the need for a checkout, because the SDK is not published.

# ADR-0539. Refuse copied and unused code

## Context

Threads that each see a part of the repository copy code and leave it unused, and the compiler does not warn of an unused `pub` item of a library.

## Decision

The step "coding standards" of `cargo xtask check` reads the text of the Rust files.

**Copies.** Twelve or more equal lines of code in a row, in two places of one crate's source, are a problem that names both places. Lines are compared without indentation. Comments, attributes, imports, `mod` lines and lines of punctuation do not count. Tests, benches, generated code and two crates with each other are not compared. A copy that has to stay says why on the line above it: `// copy: <reason>`. A mark without a copy fails.

**Unused code.** A `pub` item fails when its name stands nowhere else in the Rust files. A crate that plugin authors use sets `public-api = true` in `[package.metadata.standards]` of its manifest and is exempt. A dependency fails when no file of the crate names its library; one that is needed all the same stands in `unnamed-dependencies` of that table, with the reason.

The settings stand in the manifests, so the check's code is the same in every orewyn repository.

## Consequences

- The check goes by name, so an unused item that shares its name with a used one is missed.
- Two pull requests that each add the same block pass alone and fail together.

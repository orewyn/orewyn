# i1441. Refuse copied and unused code

Status: accepted

## Context

The owner asked on 2026-12-25 for deterministic checks that keep the code from becoming overcomplex. Many threads work on the repository at the same time, and each sees only a part of it. The [principles](../design/principles.md) say "search for code that does the job and extend it", and nothing checked that. A search of the code found:

- 22 blocks of at least 12 lines that stood in two places of one crate. Six host contracts opened a job in nearly the same lines, four recorders started the vanilla server in the same way, and the table of the 48 host contracts existed twice.
- 8 `pub` items that nothing named. The compiler does not warn of them, because `orewyn` is a library and a `pub` item of a library may have users elsewhere.

## Decision

The step "coding standards" of `cargo xtask check` has two more checks. Both read the text of the Rust files and build nothing.

**Copies.** Twelve or more equal lines of code in a row, in two places of the source of one crate, are a problem that names both places. Lines are compared without indentation. Comments, attributes, imports, `mod` lines and lines of punctuation do not count. Not compared are:

- tests and benches, which may repeat their setup so that each reads from top to bottom;
- two crates with each other: the SDK repeats some types of the model on purpose, because a plugin must not depend on the instance;
- generated code.

A copy that has to stay says why on the line above it: `// copy: <reason>`. A mark without a copy fails, so it goes when the copy goes.

At 12 lines the check found 22 blocks, few enough to read and share in one change. Shorter blocks are more often lists and signatures that only look alike: outside tests there were 40 pairs of places at 10 lines and 104 at 8. The limit can come down later.

**Unused code.** A `pub` item fails when its name stands nowhere else in the Rust files. A crate that plugin authors use sets `public-api = true` in `[package.metadata.standards]` of its manifest and is exempt. A dependency fails when no file of the crate names its library; one that is needed all the same stands in `unnamed-dependencies` of the same table, with the reason.

The check goes by name, so an unused item that shares its name with a used one is missed. It does not report an item that is used by its name. Known tools were not chosen: `cargo-udeps` needs a nightly compiler and a full build, `cargo-machete` covers only the dependencies, and copy detectors such as `jscpd` need Node.

The standards and the layering now run before clippy, since they take seconds and need no build.

## Consequences

- A thread that pastes a block, or leaves a function behind after a refactoring, learns it before the commit.
- Two pull requests that each add the same block pass alone and fail together. The thread that watches main finds it.
- The settings stand in the manifests, so the code of the check is the same in every orewyn repository.

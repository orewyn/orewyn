# ADR-0759. Refuse twin functions, repeated allows and unreached files

## Context

A review of the whole codebase made the hand-written code about 8,000 lines shorter without a change in what it does. Most of what it removed was below what [ADR-0539](ADR-0539-refuse-copied-and-unused-code.md) refuses: a helper of a few lines that a second file wrote again under another name, a test file that allowed the lints its crate root allows already, a collection asked for its first entry to learn whether it is empty, and a file that no module names. Threads that each see a part of the repository write these again.

## Decision

The step "coding standards" of `cargo xtask check` has four more checks. Each reads the Rust files and reports all it finds.

**Twin functions.** Two functions with the same body are a problem that names both. A body counts from three lines of code, compared as the copy check compares lines: without indentation, comments, attributes and imports. The name and the signature do not count. The source of a crate is compared with itself, and its tests and benches with each other, so a test helper is written once too. A twin that has to stay says why on the line above it: `// twin: <reason>`. A mark without a twin fails.

**Repeated allows.** A file does not allow or expect, for all of itself, a lint that every module that declares it already allows for all of itself. The check follows `mod name;` from the file up to the root of its crate. A file that a `#[path]` names may be compiled into a crate that allows less, so it and the modules below it may state the lints again.

**Unreached files.** A Rust file is the root of a crate, or a `mod` in the module above names it, or a string in the code ends with its name, as a `#[path]` or an `include_str!` does. Any other file fails: nothing compiles, checks or tests it.

**Long forms.** `.iter().next().is_none()`, `.iter().next().is_some()` and `.iter().count()` fail, also when rustfmt broke them over lines. Write `is_empty()` and `len()`, and give a collection of our own these methods. Clippy sees the long form only on the collections of the standard library.

## Consequences

- Two functions with the same body and different types fail and need a generic function or a mark. The mark is the cheaper answer where the types share no trait.
- The twin check does not see a function that a macro writes, and it compares text, so two bodies that differ in one name pass.
- A lint that a module above allows through a group, such as `clippy::pedantic`, is not seen as a repeat.
- A file that only a string names counts as reached, so a dead file that a hash covers passes, as `extract_data/typed.rs` of the extraction stamp does.
- A `pub` item that only tests name is still not refused: 47 of them stand in crates that are no API for plugin authors, and some are there for the tests on purpose. [Not enforced yet](../design/coding-standards.md#not-enforced-yet) has the row.

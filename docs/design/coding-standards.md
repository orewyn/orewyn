# Coding standards

This file says how Orewyn's Rust is written and which check enforces each rule. [principles.md](principles.md) holds the design principles; this file turns them into rules that a machine can check. A rule without a check is marked **review**: a reviewer or an agent applies it by hand until a check exists.

The order of preference for a new rule is: the type system, a lint, a `cargo xtask check` step, a test, and only then prose ([ADR-0097](../adr/ADR-0097-coding-standards-and-their-guardrails.md)).

## The picture of the best project

A change to Orewyn is good when all of this holds:

1. **Wrong code does not compile.** States, IDs and units are types. A value that passed a boundary is valid for the rest of its life.
2. **The compiler and clippy carry the rules.** The lint set lives in one place, every crate inherits it, and every exception states its reason next to the code.
3. **No hidden cost.** A reader sees each allocation, each deep copy and each lock. Hot paths reuse buffers and are covered by a benchmark.
4. **Memory is bounded.** Every queue, cache, buffer and length has a limit. Nothing is leaked on purpose. Shared ownership is the exception and is visible as `Arc::clone`.
5. **Failure is a value.** Libraries return typed errors that say what failed and with which input. Nothing panics outside tests.
6. **Behaviour is pinned by tests that observe what a client observes**, bugs by a regression test that failed first, and vanilla parity by reference data.
7. **Every run gives the same result.** No hash order, wall clock or unseeded randomness reaches a tick's output.
8. **One source of truth for each fact**, with generated code and docs checked against it.
9. **Every commit passes the checks of what it changes**, the latest main passes every check, and the checks run without anyone remembering to run them.

## The name

The project is **Orewyn**. A product name starts with a capital wherever a person reads it: in prose, in headings and titles, and in text a player or an admin sees ([ADR-2676](../adr/ADR-2676-product-names-are-capitalised.md)). Identifiers stay as their language or tool writes them: `orewyn` for a command, a crate, a path, a URL, a config key or a plugin ID, `OrewynExports` for a type, `OREWYN_PACKAGE` for a constant or an environment variable. The check step "coding standards" refuses a lower-case product name in Markdown prose outside `docs/adr/`.

## Where the rules are enforced

| Guardrail | Where | What it holds |
|---|---|---|
| Lints | `[workspace.lints]` in the root `Cargo.toml`, `clippy.toml` | The rules below marked **lint** |
| The name | `cargo xtask check`, step "coding standards" | No Markdown prose writes a product name in lower case, and no tracked file or path holds the old name ([the name](#the-name)) |
| No Cooper | `cargo xtask check`, step "coding standards" | No `Cargo.toml` or `Cargo.lock` names Cooper and no Rust file uses its paths ([ADR-0386](../adr/ADR-0386-the-sdk-stands-without-cooper.md)) |
| Standalone | `cargo xtask check`, step "coding standards" | No tracked file or path names a product built on Orewyn ([principles](principles.md#standalone)) |
| Lint inheritance | `cargo xtask check`, step "coding standards" | Every workspace member has `[lints] workspace = true`; `orewyn_shared::guest` and `orewyn-sdk` repeat the table apart from `unsafe_code`; a crate's own `clippy.toml` repeats the root file |
| Plugin builds | `cargo xtask plugins`, `examples`, and the `cargo-orewyn` test `own_wit_warnings` | A plugin builds for `wasm32-wasip2` with every warning denied, generated bindings included ([ADR-0162](../adr/ADR-0162-plugin-builds-deny-warnings.md)) |
| Dependencies | `cargo xtask check`, step "coding standards" | An external dependency is stated once, in `[workspace.dependencies]`, and every workspace crate takes it with `workspace = true`; path dependencies between members may be written directly |
| Ratchets | `cargo xtask check`, step "coding standards" | A change does not raise the total of `unsafe`, `#[allow]`, `map_err(\|_\|)` or built-in commands above that of main ([Ratchets](#ratchets)) |
| Lock files | `cargo xtask check`, step "coding standards" | Each plugin workspace under `test/plugins/` has a committed lock file with the versions of the root `Cargo.lock` ([ADR-0207](../adr/ADR-0207-every-plugin-lock-file-is-committed.md)); `cargo xtask sync-locks` writes them |
| Test layout | `cargo xtask check`, step "coding standards" | A crate's integration tests are one binary, `tests/it/`, and every file in it is compiled ([ADR-0189](../adr/ADR-0189-the-check-runs-its-tests-with-nextest.md)) |
| ADR numbers | `cargo xtask check`, step "coding standards" | A record is `ADR-0671-title.md` and no two share a number ([ADR-0347](../adr/ADR-0347-adrs-are-numbered-in-each-repository.md)). On a pull request, the number of a new one is that of an issue it closes or its own ([ADR-2564](../adr/ADR-2564-an-adr-takes-the-number-of-its-issue.md)). A record on main is never edited, renamed or deleted ([ADR-0605](../adr/ADR-0605-adrs-are-immutable.md)) |
| Link versions | `cargo xtask check`, step "coding standards" | `OLDEST`, the oldest link version that the build speaks, is at most the `VERSION` of the last release tag that is not a pre-release. A clone that lacks the tags of `origin` fails; when `origin` cannot be reached, the full check fails and any other warns ([ADR-0498](../adr/ADR-0498-the-link-speaks-back-to-the-last-release.md)) |
| Layering | `cargo xtask check`, step "layering" | Which crate may depend on which, and which sibling modules a module of `orewyn::vanilla`, `orewyn::storage` or `orewyn::net` may use ([Crates](#crates), [ADR-0693](../adr/ADR-0693-a-crate-for-each-concern.md)) |
| Game build | `cargo xtask check`, step "game build" | `orewyn` without the `java` feature lints, builds no `orewyn-protocol` and compiles no file of `edge` or `instance::java` ([ADR-0385](../adr/ADR-0385-game-build.md)) |
| Sizes | `cargo xtask check`, clippy | 250 lines per hand-written file, 80 lines per function |
| Complexity | `cargo xtask check`, step "coding standards" | A complexity of 20 per hand-written function ([Simplicity](#simplicity), [ADR-0538](../adr/ADR-0538-limit-the-complexity-of-a-function.md)) |
| Copies | `cargo xtask check`, step "coding standards" | No block of 12 or more equal lines of code in two places of a crate ([Simplicity](#simplicity), [ADR-0539](../adr/ADR-0539-refuse-copied-and-unused-code.md)) |
| Unused code | `cargo xtask check`, step "coding standards" | No `pub` item and no dependency that nothing names, and no `pub` item that only tests name ([Simplicity](#simplicity), [ADR-0539](../adr/ADR-0539-refuse-copied-and-unused-code.md), [ADR-2480](../adr/ADR-2480-refuse-public-items-that-only-tests-name.md)) |
| Twin functions | `cargo xtask check`, step "coding standards" | No two functions with the same body of three or more lines in the source of a crate, or in its tests and benches ([Simplicity](#simplicity), [ADR-0759](../adr/ADR-0759-refuse-twin-functions-repeated-allows-and-unreached-files.md)) |
| Twin types | `cargo xtask check`, step "coding standards" | No enum with the same variants and no struct with the same fields under one name in two of `orewyn-sdk`, `orewyn-model` and `orewyn-shared` ([Simplicity](#simplicity)) |
| Repeated allows | `cargo xtask check`, step "coding standards" | No file allows a lint for all of itself that the modules above it allow already ([Lint exceptions](#lint-exceptions), [ADR-0759](../adr/ADR-0759-refuse-twin-functions-repeated-allows-and-unreached-files.md)) |
| Unreached files | `cargo xtask check`, step "coding standards" | Every Rust file is the root of a crate or named by a `mod`, a `#[path]` or an `include_str!` ([Simplicity](#simplicity), [ADR-0759](../adr/ADR-0759-refuse-twin-functions-repeated-allows-and-unreached-files.md)) |
| Long forms | `cargo xtask check`, step "coding standards" | `is_empty()` and `len()`, never `.iter().next().is_none()`, `.iter().next().is_some()` or `.iter().count()` ([Simplicity](#simplicity), [ADR-0759](../adr/ADR-0759-refuse-twin-functions-repeated-allows-and-unreached-files.md)) |
| Generated code and docs | `cargo xtask codegen`, `docs --check` | Generated files match their source |
| Security | lints, `crates/orewyn/tests/it/config/secure_defaults.rs`, `crates/orewyn/tests/it/hostile.rs` | The rules of [security.md](security.md): no panicking index in the crates that read outside bytes, no unbounded queue, pinned secure defaults, what a hostile client observes |
| Recordings | `cargo xtask check`, step "coding standards" | A test that skips for a missing vanilla recording calls `recordings::skip`, which fails the full check ([ADR-0198](../adr/ADR-0198-the-full-check-requires-every-recording.md)) |
| Telemetry names | `cargo xtask check`, step "coding standards" | Every field of a `tracing` macro is in the attribute registry `orewyn::telemetry` ([telemetry.md](telemetry.md)) |
| Typed text | `cargo xtask check`, step "coding standards" | Every serverbound packet of the configuration and play states that can carry text is in [`typed-text.toml`](../../schema/java/typed-text.toml), with the event that lets a plugin check it or why it needs none ([ADR-3527](../adr/ADR-3527-every-packet-with-text-names-its-check.md)) |
| Rustdoc of the SDK | `cargo xtask check`, steps "coding standards" and "rustdoc of the SDK" | The language rules of [Rustdoc of the SDK](#rustdoc-of-the-sdk), and no broken link ([ADR-0670](../adr/ADR-0670-the-rustdoc-of-the-sdk-is-simplified-technical-english.md)) |
| API of the SDK | `cargo xtask check`, step "coding standards" | The names, types and parameters of [API of the SDK](#api-of-the-sdk) ([ADR-0671](../adr/ADR-0671-the-api-of-the-sdk-has-one-form-for-each-idea.md)) |
| Conflict markers | `cargo xtask check`, step "coding standards" | No tracked file holds a line that starts or ends a merge conflict, or starts its base ([ADR-0706](../adr/ADR-0706-no-merge-with-conflict-markers.md)) |
| Commit messages | `cargo xtask commit-msg`, on the title of a pull request in [GitHub Actions](../guides/github-actions.md) | Conventional commits; a `fix:` changes a test |
| Workflows | `gh actions-lock --verify`, `zizmor` and `actionlint`, in the job `Lint` of [GitHub Actions](../guides/github-actions.md) | Locked actions, read-only tokens, no untrusted text in a script |
| Test scope | `cargo xtask check` | A change runs only the tests it wrote; the full check runs only with `OREWYN_FULL_CHECK` ([ADR-0602](../adr/ADR-0602-threads-run-only-the-tests-they-wrote.md)) |
| Merges | The ruleset of main, `cargo xtask merge` | A squash merge after `Result` passed on the pull request; every test then runs on main ([ADR-3057](../adr/ADR-3057-pull-requests-merge-without-a-queue-and-main-runs-every-test.md)) |

## Ratchets

A ratchet is a rule that the code breaks already, and the number of breaches only falls. No count is stored: `cargo xtask check` counts each ratchet in the working tree and in the code where the branch left `origin/main` ([ADR-3458](../adr/ADR-3458-ratchets-compare-counts-with-main.md)). Only hand-written Rust counts, and no comment does. A string counts only in `builtin-commands`.

| Ratchet | What it counts |
|---|---|
| `unsafe` | The keyword `unsafe` |
| `allow` | The `allow`s of attributes, also inside `cfg_attr`; an `expect` does not count ([Lint exceptions](#lint-exceptions)) |
| `dropped-errors` | `map_err(\|_\| ...)`: keep the source in the error type |
| `builtin-commands` | A line of a built-in command other than `version` in tests, test plugins and the harness. These commands leave ([#3419](https://github.com/orewyn/orewyn/issues/3419)): arrange the scene with `common::scene`, and add to `test/plugins/scene` what it lacks |

`cargo xtask check` fails when the total of a ratchet is higher than where the branch left main. The failure names both totals and the files whose count rose: remove the new ones. A lower or equal total passes, so code may move between files and crates.

Without a merge base there is nothing to compare with, and the ratchets pass. A file of main that git cannot read stops the check.

To add a ratchet:

1. Add its name and its count to `RATCHETS` in `crates/orewyn/src/bin/xtask/standards/ratchets.rs`, with the count in `ratchets/count.rs` and a test.
2. Add it to the table above.

A ratchet whose total is zero is a hard rule: one breach fails. Then, where the compiler or clippy has a lint for it, turn that on in `[workspace.lints]` and remove the ratchet.

## Lint exceptions

- **lint** (`allow_attributes_without_reason`): every `#[allow]` or `#[expect]` has `reason = "..."`. A comment beside it is not enough.
- **review**: allow the narrowest item, never a whole crate, unless the reason is true of the whole crate.
- **`cargo xtask check`**: a lint is allowed once. A file does not state `#![allow(...)]` or `#![expect(...)]` for a lint that the modules above it allow already: the root of the integration tests of a crate, `tests/it/main.rs`, allows `unwrap_used`, `expect_used` and `panic` for every test file. A file that a `#[path]` names, such as a test helper that a bench also uses, may state them again.
- **review**: code that computes as Java does converts numbers through named functions, not `as` under a module-wide `allow` (`orewyn::vanilla::worldgen` uses its `math::java`).
- **review**: prefer `#[expect]` for an exception in new code, so the attribute fails when the lint no longer fires.
- Generated code is exempt: its generator writes the `allow`.

## Crates

A concern is a crate `orewyn-<concern>` with its topics as nested modules ([ADR-0693](../adr/ADR-0693-a-crate-for-each-concern.md)). An edit then compiles that crate and those above it, and its tests need nothing else.

- **`cargo xtask check`**: a crate has a row in `CRATES` of `crates/orewyn/src/bin/xtask/layering/rules/crates.rs` that names the crates it may depend on.
- **review**: a new module goes into the crate of its concern. A new crate needs a concern that others build on. Nest modules for the rest.
- **review**: what leaves for plugins ([core.md](core.md)) gets no crate.

To move a module of `orewyn` into a crate:

1. `git mv` the folder to `crates/orewyn-<concern>/src/`, and its `mod.rs` to `lib.rs`. Git then carries the open branches of others across. Change nothing else in the files that the move does not need.
2. In a large crate, keep the old paths inside it: `use crate as kernel;` in `lib.rs` makes `crate::kernel::tick` valid, and `use orewyn_model as model;` does it for a crate below.
3. Re-export it in `crates/orewyn/src/lib.rs`: `pub use orewyn_kernel as kernel;`.
4. Make `pub` only what the compiler asks for, and document it.
5. Add the row in `CRATES`, a `README.md`, and the row in the project map of `AGENTS.md`. Search `.github`, `docs` and `xtask` for the old path.
6. Move the integration tests that need only this crate and those below it to its `tests/it/`.
7. Run `cargo xtask sync-locks` and `cargo xtask check --changed --fast`, and merge at once, so that few branches meet the move.

## Types and API

- **lint** (`unsafe_code = "forbid"`): no unsafe code. The generated guest bindings are the one exception.
- **lint** (`missing_docs`): every public item has a doc comment. The first sentence says what the item is.
- **review**: newtypes for IDs and units, enums instead of booleans and strings, typestate for protocol states.
- **review**: `#[non_exhaustive]` on public enums that can grow; `#[must_use]` on results and builders (pedantic's `must_use_candidate` finds the functions).
- **review**: accept the most general borrowed type (`&str`, `&[T]`, `impl AsRef<Path>`), return owned types. Take ownership only when the function keeps the value.
- **lint** (`trivial_casts`, `trivial_numeric_casts`, pedantic's `cast_*`): no `as` cast that can lose data or does nothing. Use `From`, `TryFrom` or a typed binding.
- **lint** (`pub_without_shorthand`, `unused_qualifications`, `redundant_imports`, `unused_lifetimes`, `redundant_lifetimes`): no noise in paths, imports and lifetimes.

## Rustdoc of the SDK

Plugin authors read the rustdoc of `orewyn-sdk`, `orewyn-macros`, `orewyn-shared` and the test harness. It is in Simplified Technical English ([ASD-STE100](https://www.asd-ste100.org)), with the rules that the pages of [orewyn/docs](https://github.com/orewyn/docs/blob/main/docs/standards.md#language) follow ([ADR-0670](../adr/ADR-0670-the-rustdoc-of-the-sdk-is-simplified-technical-english.md)).

- **lint** (`missing_docs`, pedantic's `missing_errors_doc`): every public item has rustdoc, and a function that can fail says when it fails.
- **`cargo xtask check`**: at most 25 words in a sentence and 6 sentences in a paragraph. No semicolon, dash, contraction, "should", "may" or filler. This holds for each doc comment of these crates, also of a private item.
- **`cargo xtask check`**: each link in the rustdoc of the SDK and its macros leads to an item.
- **test**: the rustdoc of `#[orewyn::handlers]` lists every attribute that the macro reads.
- **review**: the first sentence says what the item is or does. Use the active voice, the present tense and one word for one thing. "Must" is a duty and "can" is a possibility. Say what an empty value, `0` or `None` means. No check compares the words with the dictionary of the standard.

## API of the SDK

One idea has one form in the public API of `orewyn-sdk`, so that a plugin author who knows one call can guess the next ([ADR-0671](../adr/ADR-0671-the-api-of-the-sdk-has-one-form-for-each-idea.md)). The name in brackets is the rule that the check prints.

- **`cargo xtask check`** (`position`): a block is a `BlockPos`, a chunk column a `ChunkPos`, a point, offset or velocity a `Vec3`, and a direction a `Rotation`. No array or tuple of numbers stands for one. A call takes `impl Into<BlockPos>` and so on, so that `[x, y, z]` works as an argument. A call that needs x and z only takes the same types and does not count `y`. The check also reads what the SDK re-exports from `orewyn-shared` by name, such as `PathQuery`, `Ray` and `Walk`. A module that the SDK re-exports whole, such as `orewyn::chunks`, is read too. `crates/orewyn-sdk/conventions.toml` lists the items that are still arrays.
- **`cargo xtask check`** (`uuid`): a UUID is a `Uuid`, not a string or a number.
- **`cargo xtask check`** (`ticket`): a call whose answer comes later returns the one `Ticket`, and the answer is an `Answer<T>` with the `ticket` and a `result: Result<T, Error>`.
- **`cargo xtask check`** (`text`): a call that shows a text to someone takes `impl Into<Text>`. There is no second call for plain strings.
- **`cargo xtask check`** (`verb`): a call of `Ctx` that changes or starts something begins with a verb from the list in `crates/orewyn/src/bin/xtask/standards/sdk/words.rs`. `set_` replaces a value, `add_` adds one, `clear_` takes back what `set_` gave, `remove_` deletes one thing, and `show_` and `hide_` go together. Add a verb only when none in the list says the same.
- **`cargo xtask check`** (`read`): a read is a noun, such as `Ctx::seed`, or begins with `has_`, `is_`, `parse_` or `with_`. It takes `&self`.
- **`cargo xtask check`** (`everyone`): a call for every player has the name of the call for one player and `_for_all`.
- **`cargo xtask check`** (`viewer`): the parameters go from who sees it, to what it is about, to the values. `viewer` is first.
- **`cargo xtask check`** (`closed`): a public enum has `#[non_exhaustive]`. One that can never get another variant says why on a line above its attributes: `// closed: <reason>`.
- **review**: a call that can fail returns the `Error` of the SDK, never a `String`. Two types with the same variants or fields are one type.

The items that broke a rule before it existed are in `crates/orewyn-sdk/conventions.toml`, each group with the issue that corrects it. The list only gets shorter: the check refuses a new breach, and also an item in the list that is correct now.

## Simplicity

- **`cargo xtask check`**: a function has a complexity of at most 20. Each `if`, `else`, `match`, loop and run of `&&` or `||` costs one, and an `if`, a `match` or a loop costs one more for each level it is nested in. A flat `match` costs one, however many arms it has. Return early, or move the nested part into a function with a name that says what it does; do not split a function into parts that only make sense together.
- A function that has to score more, such as one that copies the order of Java's checks, says so on the line above it: `// complexity: 24, <reason>`. The number is its score, so it can only go down.
- **`cargo xtask check`**: code is written once. Twelve or more equal lines in two places of a crate move to a function that both call. Tests may repeat their setup. A copy that has to stay says why on the line above it: `// copy: <reason>`.
- **`cargo xtask check`**: a function is written once. Two functions with the same body of three or more lines of code are one function that both callers use, whatever their names are. The source of a crate is compared with itself, and its tests and benches with each other: a test helper that a second test file needs moves to `tests/it/common`, or the second file imports it. A twin that has to stay, such as the same lines on two types that share no trait, says why on the line above it: `// twin: <reason>`.
- **`cargo xtask check`**: a type is defined once. Two enums with the same name and variants, or two structs with the same name, fields and field types, in two of `orewyn-sdk`, `orewyn-model` and `orewyn-shared` are one type: define it in `orewyn-shared` and re-export it. Enums with one variant, structs with one field and tuple structs do not count. An enum with `#[non_exhaustive]` and one without are two types: a plugin cannot match the first whole, and the instance matches the second whole. A pair that has to stay, such as two whose fields name different types of the same name, says why on the line above the second one, in the order of the paths: `// twin type: <reason>`.
- **`cargo xtask check`**: a question has one form. Whether a collection is empty is `is_empty()` and how many it holds is `len()`, never `.iter().next().is_none()`, `.iter().next().is_some()` or `.iter().count()`. Give a collection of our own these methods.
- **`cargo xtask check`**: every Rust file is compiled. A file that no `mod`, `#[path]` or `include_str!` names is removed, or named in the module above it.
- **`cargo xtask check`**: nothing stands in the code that nothing uses. The compiler warns of unused private items; the check finds a `pub` item whose name stands nowhere else, and a dependency that the crate never names. Remove it: git keeps it. A crate for plugin authors has `public-api = true` in `[package.metadata.standards]`, and `unnamed-dependencies` in the same table gives the reason for a dependency that no code names.
- **`cargo xtask check`**: a test does not keep code alive. A `pub` item that only tests name is private, moved to the tests or removed. Tests are the files of `test/`, `tests/` and `benches/`, those named `tests.rs`, and what stands under `#[cfg(test)]`. What is for tests on purpose says why: `// test surface: <reason>` on the line above an item, `//! test surface: <reason>` in the module docs of a file, or `test-surface = "<reason>"` in `[package.metadata.standards]` of a crate. A mark that excuses nothing fails.
- **lint** (`branches_sharing_code`, `equatable_if_let`, `single_option_map`, `unused_peekable`, `trait_duplication_in_bounds`, `type_repetition_in_bounds`): no line that stands in both branches, no pattern where a comparison does, no function that only maps an `Option` its caller could map, and no bound stated twice.
- **review**: the simplest design that meets the need ([principles](principles.md#principles)): no option, trait, layer or parameter for a use that does not exist yet.

## Errors and panics

- **lint** (`unwrap_used`, `expect_used`, `panic`, `todo`, `unimplemented`, `unreachable`, `get_unwrap`, `panic_in_result_fn`): no panic outside tests.
- **layering**: `thiserror` in libraries; `anyhow` only in binaries, developer tools and xtask.
- **review**: an error says what failed and with which input. Never drop an error silently; `unused_result_ok` (**lint**) forbids `.ok();` as a way to do so.
- **review**: index and slice only where the bound was just checked; otherwise use `get`. `indexing_slicing` and `string_slice` are not lints yet, see [Not enforced yet](#not-enforced-yet).

## Memory

- **lint** (`mem_forget`): never `mem::forget`. **review**: never `Box::leak` for a set that can grow without limit.
- **lint** (`clone_on_ref_ptr`): clone a shared pointer as `Arc::clone(&x)`, so a cheap pointer copy never looks like a deep copy and a deep copy never hides as a cheap one.
- **lint** (`redundant_clone`, `needless_collect`, pedantic's `needless_pass_by_value`, `large_types_passed_by_value`, `large_futures`, `large_stack_arrays`, `large_stack_frames`): no copy, collection or large move that the code does not need.
- **lint** (`rc_buffer`, `rc_mutex`): `Arc<[T]>` and `Arc<str>` instead of `Arc<Vec<T>>` and `Arc<String>`.
- **lint** (`large_include_file`): no large file compiled into a binary.
- **lint** (`disallowed-methods` in `clippy.toml`): no `tokio::sync::mpsc::unbounded_channel`, and no `reqwest` body read without a limit (`Response::text`, `json`, `bytes`).
- **lint** (`clippy::indexing_slicing`, `clippy::string_slice`, denied in the `lib.rs` of `orewyn::protocol`, `orewyn::net`, `orewyn::edge`, `orewyn::net::auth` and `orewyn::config`, and `indexing_slicing` in `orewyn::plugin::host`): the code that reads bytes from outside, or answers a plugin, cannot panic on an index ([security.md](security.md)).
- **review**: every collection that lives longer than one request or tick has a stated bound and a path that removes entries. Every channel is bounded. Every length from the network or a file is checked against a limit before memory is reserved for it.
- **review**: no reference cycle. A back-pointer is a `Weak` or an ID.
- **review**: a spawned task or thread has an owner that joins or aborts it. Threads start only through `orewyn::kernel::spawn_thread` (**lint** in `orewyn::kernel` and `orewyn::plugin::host`).

## Efficiency

- **review**: measure before optimising, and keep the measurement: a hot path has a criterion bench. After a change to it, run the benchmark and compare; no check does it for you ([ADR-0208](../adr/ADR-0208-performance-does-not-block-merges.md)).
- **review**: in a hot path, size a collection with `with_capacity` when the size is known, reuse a buffer with `clear()` instead of allocating a new one, and pass `&mut Vec<T>` to fill instead of returning a new vector from a loop.
- **lint** (`or_fun_call`, `format_push_string`, `iter_with_drain`, `set_contains_or_insert`, `trivially_copy_pass_by_ref`, `verbose_file_reads`): no work or allocation for a value that may not be used.
- **lint** (`iter_on_single_items`, `iter_on_empty_collections`, `needless_type_cast`, `read_zero_byte_vec`, `unnecessary_struct_initialization`): no array, cast or copy of a struct made only to be taken apart again, and no read into a buffer of no length.
- **review**: borrow instead of cloning; use `Cow` when a value is usually borrowed and sometimes changed. A `clone()` in a hot path needs a reason.
- **review**: keep logs out of inner loops; a log line in a hot path is `trace` or `debug`.

## Telemetry

Which signal to use, names, levels, cost and privacy are in [telemetry.md](telemetry.md).

- **lint** (`print_stdout`, `print_stderr`): a library logs with `tracing` and never prints, so that an admin finds every message in the log. Command-line tools, benches and the code that reports a broken log print, each with a reasoned `allow`; tests may print (`clippy.toml`).
- **review**: the message of a log line is a constant; what varies is an attribute with a name of the semantic conventions, or one of our namespaces (`minecraft`, `player`, `plugin`, `cluster`).
- **review**: a metric has no attribute whose values grow with players, worlds or time.
- **review**: a span is an operation, not a function, and none lives as long as a connection.

## Concurrency and async

- **lint** (clippy's `await_holding_lock`, `await_holding_refcell_ref`, `significant_drop_in_scrutinee`): no lock held across an `.await` or across a whole `match`.
- **lint** (`mutex_atomic`): an atomic instead of a mutex around a flag or a counter.
- **review**: no blocking call in async code; every network wait has a timeout; tasks are safe to cancel at every `.await`.
- **lint** (`infinite_loop`): a loop that never ends says so in its type or in a reasoned exception.

## Determinism

- **lint** (`disallowed-types` in `clippy.toml`): no `HashMap` or `HashSet`; `BTreeMap` and `BTreeSet` give the same order in every run.
- **lint** (`disallowed-methods` in the `clippy.toml` of `orewyn::kernel` and `orewyn::plugin::host`): no clock, unseeded hasher or thread start outside the one module that owns each.
- **lint** (`float_cmp_const`, `lossy_float_literal`, `mixed_read_write_in_expression`): no float literal that silently loses precision and no expression whose result depends on evaluation order.

## Tests

- **check** (`seeded tests`): a module of `tests/it` with property tests is in the filter of the nextest profile `seeds`, so that the full sweep runs it on every seed ([ADR-3262](../adr/ADR-3262-tests-run-on-a-fixed-seed-and-print-how-to-run-again.md)).
- **check** (`fuzz targets`): every target of `test/fuzz` builds. They are outside the workspace, so clippy does not see a signature that no longer matches ([ADR-0647](../adr/ADR-0647-the-check-builds-every-fuzz-target.md)).
- A behaviour change has an integration test that asserts what a client observes. A `fix:` commit changes a test (`cargo xtask commit-msg`).
- **check** (`fixed waits in tests`): a test waits for what must happen, never for a fixed time: a busy machine answers later than any window ([ADR-3032](../adr/ADR-3032-the-check-refuses-fixed-waits-in-tests.md)). It refuses a fixed wait (`seen`, `Player::wait`, `others_in`, `sleep` and the like) that an assertion relies on. [What to write instead](testing.md#waiting) is in the testing guide. The old ones are in the lists of `crates/orewyn/src/bin/xtask/standards/waits/old/`, which only get shorter. Only a wait that main already has may be added to them ([ADR-3110](../adr/ADR-3110-a-list-of-fixed-waits-takes-what-main-has.md)).
- **check** (`direct clock reads`): code takes the time from a `Clock` (`orewyn::clock`) that the instance passes to it, so that a test controls it ([ADR-3265](../adr/ADR-3265-time-comes-from-a-clock-that-tests-control.md)). It refuses `Instant::now`, `SystemTime::now`, `thread::sleep`, `tokio::time::sleep`, `sleep_until` and `.elapsed()`. What needs them for good is in `crates/orewyn/src/bin/xtask/standards/clock/allowed`, with a reason.
- **review**: a plugin test instance gives each call 250 ms (`plugins::HARD_DEADLINE`), so that load does not turn a long call into a trap.
- **review**: a test checks behaviour, not a constant or a copy of the implementation.
- **review**: never skip, ignore or weaken a test to make a check pass. `#[ignore]` is for measurements and carries its reason.
- Tests may `unwrap`, `expect`, `panic` and print (`clippy.toml`); a test file states that with a reasoned `allow`.
- **review**: a test writes only to temporary folders and `target/`, never into the checkout. A config default that names a relative file, such as `user-cache-file`, is set by the shared test setup (`tests/it/common`). `cargo xtask check` fails, also after the tests, when a crate holds an `ops.json`, `whitelist.json`, `banned-players.json`, `banned-ips.json` or `usercache.json`.

## Not enforced yet

These rules are measured and wanted, but turning them on today would touch too much code at once. Each line gives the count at the time of writing and the way in.

| Rule | Lint | Hits | Way in |
|---|---|---|---|
| No indexing that can panic | `clippy::indexing_slicing` | 692 | Crate by crate. Done: `orewyn::protocol`, `orewyn::net`, `orewyn::edge`, `orewyn::net::auth`, `orewyn::config`, `orewyn::plugin::host`. Next: `orewyn::storage::anvil` and `orewyn_shared::world`, which read files |
| No slicing of a string at a byte offset | `clippy::string_slice` | 18 | Rewrite the text parsers of `orewyn-sdk` with `split_at_checked` and `strip_prefix` |
| Public types implement `Debug` | `missing_debug_implementations` | 143 | Derive it per crate |
| No arithmetic that can overflow on network values | `clippy::arithmetic_side_effects` | 1316 | Only for `orewyn::protocol`, `orewyn::net` and `orewyn::edge`, through a crate-level attribute |
| The same lints for the other `test/plugins/` and `fuzz/` | the lint inheritance check | 3 workspaces | Give each workspace the table and add them to the check |

## Sources

- [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/checklist.html)
- [Pragmatic Rust Guidelines](https://microsoft.github.io/rust-guidelines/) (static verification, performance and safety sections)
- [The Rust Performance Book](https://nnethercote.github.io/perf-book/) (heap allocations)
- [Clippy's lint list](https://rust-lang.github.io/rust-clippy/master/index.html)

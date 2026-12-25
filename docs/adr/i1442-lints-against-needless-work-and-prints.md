# i1442. Lints against needless work and stray prints

Status: accepted

## Context

The owner asked on 2026-12-25 for deterministic checks that keep the code efficient and not overcomplex. The order of preference is that of [ADR 0126](0126-coding-standards-and-their-guardrails.md): a lint comes before a check of our own. About 60 clippy lints that were not on yet were measured over the workspace, all targets and features included.

Libraries printed to the error output in three places of the world generator. Such a message never reaches the log file, so an admin does not see that a chunk could not be blended or that a spawn search failed.

## Decision

The workspace table turns on, besides `print_stderr`:

- against needless work: `iter_on_empty_collections`, `iter_on_single_items`, `large_stack_frames`, `needless_type_cast`, `read_zero_byte_vec`, `unnecessary_struct_initialization`;
- for simplicity: `branches_sharing_code`, `equatable_if_let`, `single_option_map`, `trait_duplication_in_bounds`, `type_repetition_in_bounds`, `unused_peekable`.

They had 8 hits together, all fixed. Those without a hit cost nothing and stop the first one.

`print_stderr` holds everywhere. The exceptions are the command-line tools (`xtask`, `cargo-orewyn`, `orewyn::tools::bench`), the crash report and the log file, which speak when the log cannot, and examples and benches. `allow-print-in-tests` in `clippy.toml` lets tests print.

Not turned on:

- `collection_is_never_read`: 7 of its 8 hits were collections that hold connections or answers open until the end of a test, and the eighth does the same in the replay. The code is right in each of them.
- `useless_let_if_seq`: 20 hits. Many of them set the value beside other statements of the same block, and the rewrite reads worse.
- `needless_pass_by_ref_mut` (42 hits), `string_add` (32) and `str_to_string` (42): style, or signatures that a trait or a caller fixes.
- `map_err_ignore`: 274 hits; it stays in the list of rules [not enforced yet](../design/coding-standards.md#not-enforced-yet).

## Consequences

- A failed blend or spawn search is an error line in the log, with the name of the world.
- Some of these lints are in clippy's `nursery` group and may change with a toolchain. The toolchain is pinned, so a change shows up in the pull request that raises it.

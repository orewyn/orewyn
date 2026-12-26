# ADR-0540. Lints against needless work and stray prints

## Context

A message printed to the error output never reaches the log file. A lint comes before a check of our own ([ADR-0097](ADR-0097-coding-standards-and-their-guardrails.md)).

## Decision

The workspace lint table turns on:

- `print_stderr`;
- against needless work: `iter_on_empty_collections`, `iter_on_single_items`, `large_stack_frames`, `needless_type_cast`, `read_zero_byte_vec`, `unnecessary_struct_initialization`;
- for simplicity: `branches_sharing_code`, `equatable_if_let`, `single_option_map`, `trait_duplication_in_bounds`, `type_repetition_in_bounds`, `unused_peekable`.

The exceptions to `print_stderr` are the command-line tools (`xtask`, `cargo-orewyn`, `orewyn::tools::bench`), the crash report and the log file, which speak when the log cannot, and examples and benches. `allow-print-in-tests` in `clippy.toml` lets tests print.

Not turned on, as their hits are correct code, style or fixed signatures: `collection_is_never_read`, `useless_let_if_seq`, `needless_pass_by_ref_mut`, `string_add`, `str_to_string`. `map_err_ignore` is not enforced.

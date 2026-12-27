# ADR-0671. The API of the SDK has one form for each idea

## Context

The SDK grew one feature at a time. A block position is `[i32; 3]` in most calls and `BlockPos` in others, a UUID is a string or a number, three types are named `Ticket`, and a call for every player ends in one of five ways. The SDK is a preview until the API freeze ([ADR-0074](ADR-0074-the-sdk-is-a-preview.md)), so this is the time to correct it.

## Decision

- The [coding standards](../design/coding-standards.md#api-of-the-sdk) give one form for positions, UUIDs, tickets and answers, texts, names, receivers, the order of parameters and enums that can grow.
- `cargo xtask check` reads the source of `orewyn-sdk` with `syn` and refuses a public item that breaks a rule.
- The items that break one today are in `crates/orewyn-sdk/conventions.toml`, each group with its issue. An item that is correct now must leave the list, so the list only gets shorter.
- The old forms go when an issue replaces them. No deprecated copy stays.

## Consequences

- Plugins have to change when an item leaves the list. Those pull requests carry the label `breaking`.
- The check reads the source, not the resolved types. It does not see through a type alias or a macro, and it finds a UUID by the name of the parameter or field.
- An item is known by its type and name without the module. Two types with the same name share one entry, which leaves the list when both are correct.
- `orewyn-shared` is not checked, although the SDK exports some of its types.

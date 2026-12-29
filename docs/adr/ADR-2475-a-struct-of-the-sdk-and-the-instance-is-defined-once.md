# ADR-2475. A struct of the SDK and the instance is defined once

## Context

Types stood twice with the same variants or fields: in `orewyn-sdk` for plugin authors and in `orewyn-model` for the instance. [ADR-0759](ADR-0759-refuse-twin-functions-repeated-allows-and-unreached-files.md) compares the bodies of functions, so it does not see a type that is written twice.

Nine of them are enums, such as `GameMode` and `SoundCategory`. A public enum of the SDK has `#[non_exhaustive]`, so that a new variant does not break a plugin. The instance matches each of its enums whole, so that the compiler names every place that a new variant reaches. One definition cannot do both: with the attribute, every match of the instance outside the defining crate needs a wildcard arm.

## Decision

- A struct that a plugin and the instance both name is defined once, in `orewyn-shared`, which both crates depend on. `orewyn-sdk` and `orewyn-model` re-export it at their own paths. Its serde derives are behind the cargo feature `serde` of `orewyn-shared`, which `orewyn-model` turns on, so a plugin compiles no serde. `Food`, `Range`, `Score` and `ListedAdvancement` are the first four.
- An enum of the SDK that can grow and the enum of the instance with the same variants stay two types.
- The step "coding standards" of `cargo xtask check` has one more check, twin types. Among the hand-written sources of `orewyn-sdk`, `orewyn-model` and `orewyn-shared`, two enums of one name with the same variants, or two structs of one name with the same named fields and field types, that stand in two crates are a problem that names both. A type with one variant or one field does not count. An enum with `#[non_exhaustive]` and one without are not the same type.
- A pair that has to stay says why on the line above the second one: `// twin type: <reason>`. A mark without a pair fails.

## Consequences

- The check compares the types of fields as they are written. Two structs that hold the SDK's `Text` and the model's `Text` look equal and need the mark.
- A pair with one field renamed, or with a field more, passes.
- The nine enums keep two lists of variants and two tables of names. A variant that only one of them gets is not found by a check.
- An enum of the SDK that is closed (`// closed: <reason>`) and has the variants of an enum of the instance is one type, and the check says so. `Side`, the six sides of a block, is the first: the SDK re-exports `orewyn_shared::world::behaviour::Side`.

## Alternatives

- One enum with `#[non_exhaustive]` in `orewyn-shared`: the instance matches these nine enums in about 130 arms, and each match that names every variant needs a wildcard arm that hides a new variant.
- One enum without the attribute: a new variant breaks every plugin that matches it, which the rule `closed` of the SDK refuses.
- The attribute behind a cargo feature: cargo unifies features, so a build that holds a plugin and the instance sees the enum of the instance.

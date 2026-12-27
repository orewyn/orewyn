# ADR-0668. The rustdoc of the SDK is in Simplified Technical English

## Context

Plugin authors read the rustdoc of the SDK, many of them not in their first language. The pages of orewyn/docs follow ASD-STE100, and the rustdoc followed no rule. About 600 of its paragraphs held a semicolon, a "may" or a sentence of more than 25 words.

## Decision

The doc comments of `orewyn-sdk`, `orewyn-macros`, `orewyn-shared` and the test harness follow the same language rules as orewyn/docs. `cargo xtask check` enforces the ones that a script can check ([coding standards](../design/coding-standards.md#rustdoc-of-the-sdk)). It also builds the rustdoc of the SDK with warnings denied.

## Consequences

The check reads each doc comment of these crates, also of a private item, so that it needs no knowledge of what is public. It does not check the dictionary of the standard, the active voice or the tense: a reviewer does. Docs that come from the WIT files are not checked.

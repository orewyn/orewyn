# ADR-0832. The code scan leaves out test code

## Context

The CodeQL scan of [ADR-0618](ADR-0618-codeql-scans-main-once-a-day.md) reported test passwords, test keys and test messages as critical alerts. Every new test of RCON or forwarding adds more, and a real finding hides among them.

## Decision

[`codeql-config.yml`](../../.github/codeql/codeql-config.yml) leaves out `tests` folders, `tests.rs` files and `test/`. Unit tests with fixed keys or passwords go into a `tests.rs` file. Code that ships stays in the scan, `vendor/` too. No query is turned off.

## Consequences

- The scan does not see a flaw that is only in test code.
- A test module inside a source file is still scanned.
- A false finding in shipped code is reworded in the code or dismissed on GitHub with its reason.

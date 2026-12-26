# ADR-0016. Write a regression test before every fix

## Context

A fixed bug must stay fixed.

## Decision

A bug fix starts with a test that fails because of the bug, and the fix comes with it. The `commit-msg` hook refuses a `fix:` commit that changes no test file.

## Consequences

The hook checks only that a test changed, not that it failed before; reviewers check the rest.

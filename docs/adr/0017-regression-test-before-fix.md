# 0017. A regression test before every fix

Status: accepted

## Context

The owner asked that every bug gets a regression test before it is fixed.

## Decision

A bug fix starts with a test that fails because of the bug. The fix follows in the same commit (or the commit after the failing test, if the test is committed first with the fix). The commit-msg hook refuses a `fix:` commit that changes no test file.

## Consequences

Every fixed bug stays fixed. The hook checks only that a test changed, not that it failed before; reviewers check the rest.

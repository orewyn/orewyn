# 0011. A testing diamond

Status: accepted

## Context

The server's value is what a client observes. Unit tests on internals break on refactors and miss protocol bugs.

## Decision

Most tests are integration tests: each starts the server in the same process on a free port and drives it with the test client over the real protocol. They assert only what a client can observe. Property tests cover codec round-trips. Capture tests check vanilla traffic. Fuzz targets cover each state and direction.

## Consequences

Tests survive refactors. Integration tests need short, configurable timeouts so they stay fast.

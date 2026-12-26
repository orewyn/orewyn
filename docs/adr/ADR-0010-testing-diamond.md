# ADR-0010. Test mostly through the real protocol

## Context

The value of orewyn is what a client observes, and unit tests on internals break on refactors and miss protocol bugs.

## Decision

Most tests are integration tests: each starts an instance in the same process on a free port and drives it with the test client over the real protocol. They assert only what a client can observe. Property tests cover codec round-trips, capture tests check vanilla traffic, and fuzz targets cover each state and direction.

## Consequences

Tests survive refactors. Integration tests need short, configurable timeouts to stay fast.

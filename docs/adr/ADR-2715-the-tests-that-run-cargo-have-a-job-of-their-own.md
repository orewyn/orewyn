# ADR-2715. The tests that run cargo have a job of their own

## Context

A shard starts without a target folder, so each test that runs cargo compiled the SDK and its dependencies again. They were the longest tests of the suite, and each compiler used every processor of its runner while other tests ran beside it.

## Decision

No shard runs the tests of `cargo orewyn` or the guest build of `orewyn-shared`. The job *Tests that run cargo* runs them in a pull request, the merge queue and the nightly run, whenever the tests run, from the build of main. The build of main runs them too, so that the cache holds what they compile in `target/tmp`. `cargo xtask shards` names them once, for the shards that leave them out and for `--cargo-tests`, which runs them.

## Consequences

A pull request that needs tests runs all of them, also those that its change cannot break, and holds one runner more. The cache of the build of main grows by their target folders, and a test that fails on main keeps that commit's build from being saved. A new test that runs cargo goes into the filter in `shards.rs`.

# ADR-2793. The test plugins build in a job of their own

## Context

*Build the tests* compiled the test plugins beside the tests on the same four processors. After a change to a crate that the plugins use, the plugins alone took about five minutes there, and `orewyn-shared` compiles once for each world and each plugin with its own WIT.

## Decision

In a pull request and in the merge queue, the job *Build the test plugins* builds them on a runner of its own, beside *Build the tests*, and hands them to the shards as an artifact of its own. `cargo xtask shards --plugins-elsewhere` builds no plugins, except when the tests are so few that they run in that job. A shard waits for both jobs. The build of main stays one job, because it saves one cache.

## Consequences

A run that builds tests holds one runner more. It does so also when the plugins did not change, and the job then only restores and hands on what the build of main holds. The plugins still compile the shared crates many times.

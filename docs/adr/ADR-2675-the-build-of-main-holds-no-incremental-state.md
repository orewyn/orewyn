# ADR-2675. The build of main holds no incremental state

## Context

Every job that compiles downloads the build that main keeps, and every shard downloads the test programs. Most of that build was the compiler's incremental state, and the plugins with bindings of their own each compiled the same tools again.

## Decision

- No job of the check compiles with incremental state. The test programs are stripped of their symbols.
- The plugins with bindings of their own share one build folder, `target/nested/with-wit`. A compiler flag that names the plugin keeps the SDK of each apart from the others.
- A build that has grown past 10 GB is deleted, and the job starts from nothing.

## Consequences

- A crate that changed, and each crate that depends on it, is compiled whole. That takes longer than from the incremental state, and the smaller download makes up for it.
- A crash in a test on GitHub shows no function names. A local run does.
- The plugins with bindings of their own build one after another, because cargo locks the build folder.
- A developer's own build keeps its incremental state.

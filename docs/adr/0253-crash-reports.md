# 0253. Crash reports

Status: accepted

## Context

The operations milestone needs crash reports with the version, the config without secrets, the plugin list and the last ticks' replay when recording is on. A replay file cannot be cut to its last ticks: each tick builds on all before it.

## Decision

- The binary installs a panic hook. It prints the redacted message instead of Rust's default one and writes `crash-report-dir/crash-<ms>-<pid>-<n>.txt`, readable by the instance's user only.
- When recording is on, the report has a redacted copy of the whole recording next to it, so the last ticks replay. A recording over 256 MiB is not copied; the report names it.
- The recorder flushes whenever its queue is empty, so the file holds every finished tick. The tick that panicked is not in it.
- One process writes at most five reports.
- The hook does not stop the process: a panic in one connection's task stays that connection's failure.

## Consequences

A report can be sent to a developer after a look. A panic of the kernel thread leaves a process that no longer ticks; restarting it is left to the supervisor, and a later change can make it exit. Recording with many idle ticks makes one small write each tick.

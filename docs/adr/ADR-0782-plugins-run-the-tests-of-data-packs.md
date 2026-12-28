# ADR-0782. Plugins run the tests of data packs

## Context

A plugin may take the name `test` and then has to do what the built-in command does ([ADR-0566](ADR-0566-a-plugin-takes-a-vanilla-name.md)). The instance runs the tests of data packs ([ADR-0445](ADR-0445-the-test-command-runs-one-test-at-a-time.md)), and a plugin had no call for them ([#1750](https://github.com/orewyn/orewyn/issues/1750)).

## Decision

- A new host contract `host:tests/run` with its own permission runs, resets, clears and stops tests. A test is named by its ID and placed at a test instance block that the plugin chooses. Where the block goes and which block is closest are the plugin's to decide.
- A run with a tag gets one message with how it ended: passed, failed, stopped or not run. It arrives in a later tick, as an answer of a command line does, so a handler never runs while a test is being started or stopped.
- The changes are made at the end of the tick. A plugin makes at most 64 in one tick.

## Consequences

- One test still runs at a time, also across plugins and operators, so a plugin's run ends as stopped when another starts.
- A test environment changes game rules, time, weather or difficulty while the test runs ([ADR-0449](ADR-0449-test-environments-hold-for-one-run.md)), so the permission lets a plugin make the changes that the data packs of the admin describe.
- A test ends as stopped when its world is unloaded or reset.

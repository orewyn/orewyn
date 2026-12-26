# i1584. One table says which plugin hears an event

Status: accepted

## Context

Since [ADR i1582](i1582-each-plugin-runs-once.md) the set of plugins changes only at a reload. The kernel still looked at every plugin for each event, each system call, each claim and each trap, and looked up names in ordered maps on the way. With 1,024 plugins that do not listen, a tick took 16 times as long as with one.

## Decision

- The kernel has one table of the loaded plugins, built at start and at a reload. For each event number it holds the plugins that subscribe, decide and react. It also holds the plugins with queries, the plugins that claim blocks, the lane of each plugin and its place by ID.
- An event has a number, its place in the catalog. A component has a number in the store, which stays. A plugin is its place in the schedule. The queries of a plugin are compiled to component numbers when the table is built.
- A name is looked up where it enters: when a group of events starts, and when a plugin names a query or a component in a write.
- A plugin that traps raises a signal. The kernel asks the plugins for their traps only in a tick with a raised signal.
- A plugin that was turned off stays in the table. Each caller checks that it is on.
- The order of calls is the order of the schedule, as before.

## Consequences

A plugin that does not listen costs a tick nothing. A new way for the kernel to call plugins must take its list from the table, not from the schedule. A new kind of `PluginInstance` must raise the signal on a trap, or its traps are not counted.

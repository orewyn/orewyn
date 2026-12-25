# i1052. Backups copy the world folders

Status: accepted

## Context

An operator needs backups of a running instance that restore to the worlds as they were at one tick ([#1052](https://github.com/orewyn/orewyn/issues/1052), part of [#286](https://github.com/orewyn/orewyn/issues/286)). The milestone prompt wants the tick to stop only for the snapshot. It suggests backing up through the storage contract.

## Decision

- A backup copies the file or folder at the `path` of each saved world of the config. It does not go through the storage contract: that would read and write every chunk, and would leave out what a save holds besides chunks.
- At the end of a tick the instance saves everything, then copies on a thread of its own. Until the copy is done, no chunk of a copied world is written; changed chunks stay in memory and are written afterwards.
- A save that must write everything, at `save-all` or at a stop, first waits for the copy.
- A backup is written under a `.partial` name and renamed when it is whole. Its manifest names the worlds of each copy, not their paths.
- `orewyn restore` runs with the instance stopped, takes the session lock of each world, renames what is there and copies the backup in. There is no restore of a running world.

## Consequences

A backup of an Anvil world is a set of vanilla world folders that vanilla opens too. The tick stops for one save, as at `save-all`. Each backup is a full copy, which costs disk space and time with the size of the world. Files other than chunks that change during a copy are kept as they were at the tick ([ADR i1159](i1159-a-backup-pins-the-other-files.md)). A storage plugin that keeps its worlds elsewhere is not backed up; #286 keeps that, the saved worlds of plugins, the plugin database and the cluster storage.

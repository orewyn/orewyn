# 0520. A folder for each plugin

Status: accepted

## Context

Plugin settings were a `settings` table of `orewyn.toml` ([ADR 0116](0116-plugin-settings.md)). A large plugin needs more than one flat table: kits, arenas, messages, a map. The owner asked for `orewyn.toml` to hold only the basic configuration of a plugin, and for each plugin to register the rest in a folder of its own, with several files including a configuration file.

## Decision

- The folder is `<plugins.dir>/<namespace>.<name>/`, with `.` for `:` and `/`. A plugin ID holds no `.`, so no two IDs share a folder, and no folder lies inside another. The name is valid on every operating system.
- A plugin registers its default files in its manifest, `[plugin.files]`, each a path and its text. The instance writes a missing file when the plugin starts and never replaces one. A folder that cannot be written is logged, and the defaults apply from memory.
- `config.toml` holds the settings. `ctx.setting` reads it, and the values of the parent IDs for keys it does not set. `[plugins."<id>".settings]` is gone: `orewyn.toml` refuses it.
- `host:settings/read` gains `files` and `file`, with the same permission. A plugin names a path, never a folder, so it reads only its own.
- A replay records the digest of each file, and refuses to run when one differs.
- `ponytail:` a folder is read when its plugin first runs; a restart applies a change. Upgrade path: watch the folders and hand the values to the kernel with the swap of a reload, at a tick boundary.
- `ponytail:` default files are text inside the manifest. Upgrade path: `cargo orewyn build` reads them from a `config/` folder of the crate.
- Rejected: a file system for plugins (`wasi:filesystem`). The host links no WASI, and a read of a disk inside a tick breaks replays and deadlines.

## Security

- What is new: a file reader. Who controls the bytes: the admin and, for defaults, the plugin author.
- Bounds: 64 files and 8 MiB for each folder; the manifest section is 256 KiB at most.
- Paths: up to four parts of letters, digits, `.`, `_` and `-`, none starting with `.`, checked in the manifest and again on disk. Symbolic links are skipped. A default is written with `create_new`, so it follows no link and replaces nothing.
- A file that is not valid stops the start with its path. Settings whose names say that they are secrets are kept out of the logs, and the folders are not in a crash report.
- What a plugin reaches: its own folder, and the settings of its parent IDs, as before.
- Writing: a plugin writes nothing.

## Consequences

An admin moves each `settings` table to `plugins/<namespace>.<name>/config.toml`. Plugins can ship maps, kits and message files up to the limit; larger data is still baked into the package ([ADR 0265](0265-worlds-baked-into-a-plugin.md)).

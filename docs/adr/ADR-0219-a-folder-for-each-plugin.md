# ADR-0219. A folder for each plugin

## Context

A large plugin needs more than one flat table of settings, such as kits, arenas, messages and a map, and `orewyn.toml` holds only the basic configuration of a plugin.

## Decision

- The folder is `<plugins.dir>/<namespace>.<name>/`, with `.` for `:` and `/`. A plugin ID holds no `.`, so no two IDs share a folder and none lies inside another.
- A plugin registers its default files in its manifest, `[plugin.files]`, each a path and its text. The instance writes a missing file when the plugin starts and never replaces one. A folder that cannot be written is logged, and the defaults apply from memory.
- `config.toml` holds the settings. `ctx.setting` reads it, and the values of the parent IDs for keys it does not set. `orewyn.toml` refuses `[plugins."<id>".settings]`.
- `host:settings/read` has `files` and `file`, with the same permission. A plugin names a path, never a folder, so it reads only its own folder and the settings of its parent IDs. Plugins write nothing.
- Bounds: 64 files and 8 MiB for each folder, and a manifest section of at most 256 KiB.
- Paths have up to four parts of letters, digits, `.`, `_` and `-`, none starting with `.`, checked in the manifest and again on disk. Symbolic links are skipped. A default is written with `create_new`, so it follows no link and replaces nothing.
- A file that is not valid stops the start with its path. Settings whose names say that they are secrets are kept out of the logs, and the folders are not in a crash report.
- A replay records the digest of each file and refuses to run when one differs.

A file system for plugins (`wasi:filesystem`) is rejected: a disk read inside a tick breaks replays and deadlines.

## Consequences

A folder is read when its plugin first runs, so a restart applies a change. Larger data is baked into the package ([ADR-0185](ADR-0185-worlds-baked-into-a-plugin.md)).

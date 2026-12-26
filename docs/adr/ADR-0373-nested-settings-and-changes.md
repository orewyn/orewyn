# ADR-0373. Nested settings, added keys and changes at run time

## Context

A plugin's `config.toml` ([ADR-0219](ADR-0219-a-folder-for-each-plugin.md)) needs nested tables, keys that an update brings, and changes without a restart.

## Decision

- `host:settings/read` has `tree`: a TOML file of the folder with every value and its line, in the byte form of `orewyn_shared::world::config`. `get` and `keys` answer flat values only; tables, and lists that hold lists or tables, are left out.
- `host:settings/write` (its own permission, which the admin approves, never in decide) has one call, `add`: a value at a dotted key of a `.toml` file of the plugin's own folder, under a comment, only when the key is not set. It cannot change or remove what is there, so a plugin cannot erase what the admin wrote. The rest of the file, comments included, is kept.
- The instance reads the folders every second, off the tick thread. What differs goes to the kernel as an input, is applied at a tick boundary and reaches the plugin and its child IDs as `#[orewyn::settings_changed]`. A `config.toml` that is not valid is logged and not applied.
- An added key applies at the next tick boundary, in an order that no thread decides, so a replay repeats it. The writing thread applies the key to what the disk holds then and replaces the file in one step.
- A replay takes the changes from the recording and writes no file.
- Limits: 64 files and 8 MiB for each folder, also for `add`; a key is at most 16 parts and 256 bytes; a comment's control characters are replaced; a full kernel queue delays a change and drops none.
- Paths follow [ADR-0219](ADR-0219-a-folder-for-each-plugin.md), `.toml` only, in the plugin's own folder. A target that is not a plain file, such as a symbolic link, is not written. No link inside a folder is followed on a write, and the new file keeps the permissions of the old one.
- Values of secret names, also in nested tables, are hidden from logs and recordings. A recording holds the bytes of an edited file; a file whose name says it is a secret, such as `token.txt` or a `.pem`, is left out.

## Consequences

A plugin that reads a setting once at start must read it again in `settings_changed`. `ponytail:` the folders are polled; the upgrade path is the file system's notifications. `ponytail:` a replay compares the folders with their digests at the start, so a run that added a key cannot be replayed from the changed folder; the upgrade path is to keep the start contents in the recording.

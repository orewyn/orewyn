# i0527. Nested settings, added keys and changes at run time

Status: accepted

## Context

A plugin read its `config.toml` as flat text ([ADR 0580](0580-a-folder-for-each-plugin.md)): a nested table stopped the start, a key that an update of the plugin brought stayed missing from the admin's file, and a change needed a restart.

## Decision

- `host:settings/read` gains `tree`: a TOML file of the folder with every value and its line, in the byte form of `orewyn_shared::world::config`. `get` and `keys` still answer flat values only; tables, and lists that hold lists or tables, are left out instead of stopping the start.
- `host:settings/write` (its own permission, never in decide) has one call, `add`: a value at a dotted key of a `.toml` file of the plugin's own folder, under a comment, only when the key is not set. It cannot change or remove what is there. `toml_edit` keeps the rest of the file, comments included.
- The instance reads the folders every second, off the tick thread. What differs goes to the kernel as an input, is applied at a tick boundary and reaches each copy of the plugin and of its child IDs as `#[orewyn::settings_changed]`. A `config.toml` that is not valid is logged and not applied.
- An added key is in memory at once. The same thread writes it to the file, applying the key to what the disk holds then, and replaces the file in one step.
- A replay takes the changes from the recording and writes no file. Protected secrets are removed from the recorded bytes.
- `ponytail:` the folders are polled. Upgrade path: the file system's notifications.
- `ponytail:` a replay compares the folders with their digests at the start, so a run that added a key to a file cannot be replayed from the changed folder. Upgrade path: keep the start contents in the recording.
- Rejected: a call that replaces a whole file. A plugin could then erase what the admin wrote.

## Security

The answers to the six questions of [the security standards](../design/security.md):

- New: a file writer for plugins, and a reader that runs while the instance does.
- Who controls the bytes: the admin for files, the plugin author for keys, values and comments.
- Bounds: 64 files and 8 MiB for each folder, also for `add`; a comment's control characters are replaced; a full kernel queue delays a change and drops none.
- Paths: the rules of ADR 0580, `.toml` only, in the plugin's own folder. A target that is not a plain file, such as a symbolic link, is not written.
- Permission: `host:settings/write`, which the admin approves.
- Secrets: values of secret names, also in nested tables, are hidden from logs and recordings.

## Consequences

An admin edits a setting without a restart. A plugin that reads a setting once at start must read it again in `settings_changed`.

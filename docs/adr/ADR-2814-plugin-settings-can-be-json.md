# ADR-2814. A plugin's settings file can be JSON

## Context

A plugin reads its folder as bytes, but only TOML as settings ([ADR-0219](ADR-0219-a-folder-for-each-plugin.md), [ADR-0373](ADR-0373-nested-settings-and-changes.md)). Admins and tools often write JSON. `serde_json`'s values keep no line numbers, which a plugin's messages need.

## Decision

The settings file is `config.toml` or `config.json`, and `config_tree` reads any `.json` file of the folder as JSON. The extension picks the reader in one place, `orewyn-config`'s `plugin_values`; another format adds a reader there.

A folder has one settings file: two stop the start, and while the instance runs they are logged and not applied. A plugin's default settings file is not written when the admin has the other format. A parent and a child can differ.

The JSON reader checks the syntax with `serde_json` and walks the text for the lines. It refuses a key that is there twice, takes `null` as not set and takes at most 64 levels of objects and arrays. Its errors give line, column and reason and no text of the file ([ADR-0626](ADR-0626-a-parse-error-never-quotes-the-line.md)).

Keys are added to TOML files only. Adding to `config.toml` in a folder with `config.json` gives `false` for a key that the JSON file sets and an error for any other, so that no plugin makes a second settings file.

## Consequences

A plugin that adds keys on an update cannot add them to a `config.json`; writing JSON is a later decision. A `.json` file other than the settings file is checked only when a plugin reads it.

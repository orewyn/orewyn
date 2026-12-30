# ADR-2817. A plugin adds keys to JSON and YAML files, as text

## Context

`host:settings/write` added keys to TOML files only ([ADR-0373](ADR-0373-nested-settings-and-changes.md)), so a plugin could not bring the keys of a new version to an admin who writes `config.json` or `config.yml`. It extends ADR-0373 and replaces the last rule of [ADR-2814](ADR-2814-plugin-settings-can-be-json.md) and [ADR-2816](ADR-2816-plugin-settings-can-be-yaml.md), that keys are added to TOML files only.

## Decision

- `add` takes a `.toml`, `.json`, `.yml` or `.yaml` file of the folder. The value stays TOML text for each format.
- A call that names a settings file goes to the settings file that the folder has, in whichever format. So a plugin names `config.toml` and does not ask which format the admin has, and the folder never gets two.
- In JSON and YAML the new lines are put into the text, so that everything else stays byte for byte, save the comma that JSON needs. `toml_edit` still writes TOML. No second YAML parser: the places come from `saphyr-parser`.
- Before the file is taken, it is read again. The tree must be the old one and the new key, else the call fails and the file stays.
- A comment goes above a YAML key. JSON has no comments, so it is left out.
- The call also fails for a key that needs a YAML table written as `{...}`, for a key or a table of it that is `null` or has no value, because filling it would change what is there, and for `inf` and `nan`. A date is added as text.

## Consequences

A plugin that returns the error of `add` from `start` does not start on a file that takes no key. A new table is indented by two spaces in YAML, whatever the rest of the file uses. The limits can be widened later.

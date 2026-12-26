# ADR-0642. Refusals escape the strings of a manifest

## Context

A plugin author chooses file paths, component, query, event and field names, command syntax and TOML keys. A refusal repeats them to the admin, where a control or bidirectional character can add a false line or send an escape sequence. [ADR-0641](ADR-0641-permission-names-are-visible-ascii.md) covers permission names only.

## Decision

The `Display` of `ManifestError`, `GraphError` and a conflict report's `Problem`, and the refusals of a reload's component checks, show these strings through one function, `plugin::visible`. It escapes every character but visible ASCII and the space. The strings themselves are not refused. A manifest that does not parse is told by line, column and reason, as a config is ([ADR-0626](ADR-0626-a-parse-error-never-quotes-the-line.md)).

## Consequences

A refusal shows a non-ASCII name as `\u{..}`. A manifest parse error no longer quotes the line, and a value that has the wrong type or is an unknown variant is not repeated. A new message that repeats a manifest string outside these types must call `visible`.

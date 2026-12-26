# ADR-0624. A parse error never quotes the line

## Context

The `Display` of a `toml` error quotes the line at fault, and its reason can repeat the value. That line can hold a password or a secret, and the error reaches stderr, the log and pasted bug reports before any secret is known to the redaction module.

## Decision

A config or a plugin's `config.toml` that does not parse is told by line, column and reason, never with its text. A value that the reason would repeat is left out. `ConfigError::Parse` holds this text, not the error of `toml`, and has no `From`, so the quoting error cannot come back through `?` or an error chain.

## Consequences

The admin opens the file to see the line. The name of an unknown key is still shown, so a secret typed where a key belongs is shown too. A new reader of a TOML file that can hold a secret must use the same helper (`config/toml_error.rs`).

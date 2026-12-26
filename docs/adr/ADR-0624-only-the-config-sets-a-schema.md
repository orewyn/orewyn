# ADR-0624. Only the config sets a database schema, and unverified database TLS warns

## Context

A manifest chose its schema, and the approval of `host:database/use` did not show it; on SQLite a schema is another file beside the main one. MySQL and PostgreSQL URLs go to the driver unchanged, whose default TLS mode does not verify the server ([#1841](https://github.com/orewyn/orewyn/issues/1841)).

## Decision

A plugin whose manifest asks for a `schema` does not load unless the config sets its namespace, `[plugins."<id>".database]`. A manifest still asks for a prefix or a suffix. An instance whose database is on another machine, with a TLS mode other than `verify-ca`, `verify-full`, `VERIFY_CA` or `VERIFY_IDENTITY`, logs a warning at start and connects as before.

## Consequences

An admin of a plugin that asked for a schema adds it to the config. We chose this over showing the namespace in the approval: it needs no new part of the approval. A prefix or a suffix is still no boundary of rights. We warn and do not refuse, because a private network without certificates is a common setup. `verify-ca` does not check the host name and is accepted, for a private certificate authority. A PostgreSQL `hostaddr` is not looked at.

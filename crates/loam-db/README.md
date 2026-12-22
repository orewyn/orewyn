# loam-db

Purpose: the database of the plugins: SQLite, MySQL and PostgreSQL, table namespaces, transactions and migrations ([design](../../docs/design/database.md)).

Public API: `Database` (one for an instance), `Queue` (one for each plugin; requests run in order), `Namespace`, `Limits`, `Kind`, and the types of `loam-db-wire`.

Tests run on SQLite, and on MySQL and PostgreSQL when `LOAM_TEST_MYSQL` and `LOAM_TEST_POSTGRES` hold the URL of an empty database.

Must not depend on the kernel, the host or the protocol.

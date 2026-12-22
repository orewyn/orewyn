# loam-db-wire

Purpose: one encoding for what a plugin asks of the database and what it gets back, so the SDK (in the guest) and `loam-db` (in the host) cannot drift apart ([ADR 0222](../../docs/adr/0222-the-database-is-a-host-service.md)). `no_std`, no dependencies.

Public API: `Value`, `Statement`, `Migration`, `Sql`, `Request`, `Output`, `Reply`, and `encode` / `decode` of the `Wire` types.

Must not depend on any other crate of Loam.

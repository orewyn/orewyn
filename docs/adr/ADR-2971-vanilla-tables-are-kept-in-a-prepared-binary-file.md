# ADR-2971. Vanilla tables are kept in a prepared binary file

## Context

A start parses thousands of JSON files of the vanilla data and builds the same tables from them each time. Joining the files without parsing them ahead would save only the opens and reads, which are a small part of the cost.

## Decision

- The instance keeps the tables that it makes from the vanilla files in one file, `data/vanilla/<version>/prepared.bin`. A start that finds none that fits builds the tables from the JSON files, as before, and then writes it. Only the instance writes it, never `extract-data`.
- The tables are Rust types with `Serialize` and `Deserialize`, encoded with `postcard`. It is small, uses `serde`, which the types can already derive, and Wasmtime already brings it into the build. A zero-copy format such as `rkyv` is not used: its archived types would reach into all code that reads a table.
- `postcard` cannot read a `serde_json::Value`. A table holds typed fields, or JSON as compact text where a reader needs the document itself.
- The file has a section for each table. A section is decoded alone, so sections can be decoded on several threads, and a new table adds a section and changes no other.
- A section holds only what follows from the vanilla files alone, before tags are resolved and before data packs. Tags, filters and packs are applied on top by the same code as without the file, so there is one path and data packs change what they changed before.
- The header holds a magic number, the vanilla version, the extraction hash ([ADR-0411](ADR-0411-stale-vanilla-data-is-refused.md)), a hash of the code and a SHA-256 of each section. The hash of the code is made by the build script of `orewyn` from the sources of the crates that define or build a table and from `Cargo.lock`, so nobody bumps a format number. A file where any of these differs is made again, never used.
- The file is read within a size limit, a damaged file never panics, and the reader has a fuzz target. It is written atomically, so instances that share a data folder can start at the same time. A folder that cannot be written costs a warning, not the start.
- The container is the crate `orewyn-prepared` ([ADR-0693](ADR-0693-a-crate-for-each-concern.md)). It knows no table. Each type derives in its own crate, and `orewyn` lists the sections.
- The file is Mojang's data in another form: it is never committed or shipped ([ADR-0011](ADR-0011-vanilla-data-not-committed.md)).

## Consequences

- The first start after an update of Orewyn or an extraction takes as long as a start without the file.
- A change to any source that the code hash covers makes the file again, also when no table changed.
- An edit by hand of a vanilla JSON file is not seen. Delete `prepared.bin` after one, or use a data pack, which is always read.
- The SHA-256 finds damage, not an attacker: who can write to the data folder is trusted, as with the JSON files.
- What is built from the tables after tags and packs still costs time at each start.

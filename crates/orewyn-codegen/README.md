# orewyn-codegen

The packet codec generator. It reads `schema/java/` ([format](../../schema/README.md)) and writes Rust.

The build scripts of `orewyn-protocol` (the codecs) and `orewyn-model` (the version constants) run it into `OUT_DIR`, so the output is not committed. `cargo xtask codegen` checks the schema against the vanilla packets report.

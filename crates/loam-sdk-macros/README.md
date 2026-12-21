# loam-sdk-macros

Preview: this API changes before 0.7.3.

The macros of the Loam SDK, used through the `loam` crate (`loam-sdk`): `#[loam::plugin]`, `#[loam::handlers]` with its method attributes, `#[loam::provides]` and `loam::contract!`. Each macro reads `loam.toml` at compile time and fails the build, with the file and line, when the manifest does not parse, a handler is for an event that the plugin does not subscribe to, or the code uses a contract that the manifest does not declare ([ADR 0086](../../docs/adr/0086-the-manifest-file-and-how-it-is-embedded.md)).

The macros depend on no host crate.

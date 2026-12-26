<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="orewyn" src="../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn-macros

Preview: this API changes before 0.7.3.

The macros of the orewyn SDK, used through the `orewyn` crate (`orewyn-sdk`): `#[orewyn::plugin]`, `#[orewyn::handlers]` with its method attributes, `#[orewyn::provides]` and `orewyn::contract!`. Each macro reads `orewyn.toml` at compile time and fails the build, with the file and line, when the manifest does not parse, a handler is for an event that the plugin does not subscribe to, or the code uses a contract that the manifest does not declare ([ADR 0086](../../docs/adr/0086-the-manifest-file-and-how-it-is-embedded.md)).

The macros depend on no host crate.

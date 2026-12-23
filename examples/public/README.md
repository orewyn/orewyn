# Public instance

Online mode on every address, with a cap on connections in total and per address, no hot reload, and no permission that you did not approve. Gameplay is still small ([what works](../../docs/guides/run.md#what-works)).

From the repository root:

```sh
cd examples/public
../../target/release/loam-server
```

A plugin that you add to `plugins/` stays off until its permissions are listed in `loam.toml` ([plugin guide](../../docs/guides/plugins.md#approve-permissions)).

Operators, bans and the whitelist are files in this directory, in vanilla's formats. Type `op <name>`, `ban <name>` and the other [commands](../../docs/guides/commands.md) on the terminal of the instance.

# Example configurations

Each directory holds one `loam.toml` for a different way to run Loam, and a README that says what it gives you. Every key that a file leaves out keeps its default ([config reference](../docs/reference/config.md)).

| Directory | What you get | Plugins |
|---|---|---|
| [vanilla](vanilla/) | The vanilla overworld in online mode | none |
| [local-development](local-development/) | Offline mode on this machine only, with the event inspector and replay recording | none |
| [public](public/) | An instance that strangers can reach: connection limits and permissions approved one by one | `example:status` |
| [void](void/) | A void world, the start of a lobby | none |
| [nether-and-end](nether-and-end/) | The vanilla overworld, Nether and End | none |
| [example-plugins](example-plugins/) | A skyport lobby with matches and an animated server list | `example:status`, `example:skyport`, `example:lobby` |
| [lucky-block](lucky-block/) | A flat world with lucky blocks to punch | `example:flat`, `example:lucky-block` |

## Run one

Build Loam and fetch the vanilla data once, as in the [run guide](../docs/guides/run.md). Then start the instance from inside the example's directory:

```sh
cd examples/vanilla
../../target/release/loam-server
```

Worlds, plugins, logs and the plugin cache then stay in that directory, and git ignores them. The files find the vanilla data through `data-dir = "../../data/vanilla"`, so change that key if you copy a directory somewhere else.

An example that needs plugins says in its README which packages to copy.

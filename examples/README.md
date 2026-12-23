# Example configurations

Each directory holds one `orewyn.toml` for a different way to run orewyn, and a README that says what it gives you. Every key that a file leaves out keeps its default ([config reference](../docs/reference/config.md)).

| Directory | What you get |
|---|---|
| [vanilla](vanilla/) | The vanilla overworld in online mode |
| [local-development](local-development/) | Offline mode on this machine only, with the event inspector and replay recording |
| [public](public/) | An instance that strangers can reach: connection limits and permissions approved one by one |
| [void](void/) | A void world, the start of a lobby |
| [nether-and-end](nether-and-end/) | The vanilla overworld, Nether and End |

## Run one

Build orewyn and fetch the vanilla data once, as in the [run guide](../docs/guides/run.md). Then start the instance from inside the example's directory:

```sh
cd examples/vanilla
../../target/release/orewyn
```

Worlds, plugins, logs and the plugin cache then stay in that directory, and git ignores them. The files find the vanilla data through `data-dir = "../../data/vanilla"`, so change that key if you copy a directory somewhere else.

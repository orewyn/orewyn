# Status: an animated server list

Changes what players see in the multiplayer server list before they join: an icon and MOTD that
change on every refresh, the names of the players online when they hover over the player count,
and a version text.

One package holds three plugins. Each one can be turned off on its own.

| Plugin ID | What it changes | Permission |
|---|---|---|
| `example:status` | The version text | none |
| `example:status/frames` | The MOTD and the icon, a new one on each ping | none |
| `example:status/sample` | The list shown on hover over the player count | `host:players/read` |

## Install

From the repository root:

```sh
cargo xtask plugins
cp plugins/target/packages/orewyn_example_status.wasm /path/to/instance/plugins/
```

## Configure

All three are on once the package is in the plugin folder. The defaults approve every permission;
with `approve-all-permissions = false`, approve the one that needs it:

```toml
[plugins."example:status/sample"]
permissions = { approved = ["host:players/read"] }
```

To turn one off, set it to `false`. A setting on `example:status` also covers its children unless
a child has its own:

```toml
[plugins]
"example:status" = false          # the version text and, with it, both children
"example:status/sample" = true    # except the hover list
```

The plugin has no settings of its own: the texts and icons are in its code. While
`example:status/frames` is on, its MOTD and icon replace the ones in your config.

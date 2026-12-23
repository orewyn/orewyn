# foundation template

Preview: this API changes before 0.7.3.

One plugin that is a foundation and an extension at once (`kind = ["foundation", "extension"]`). As a foundation it provides the two test engine contracts, `test:engine-motion/api` (exclusive) and `test:engine-collision/api` (shared). As an extension it sets the MOTD of the server list.

- `engine/` is the plugin.
- `caller/` is a small extension that calls both contracts and shows the answers in the server list. The tests of `engine/` load it next to the plugin, because a plugin cannot call its own contracts.

Declares: instance scope only (a plugin that handles the server list ping has no world).

```
cargo orewyn build
cargo orewyn test       # calls each contract and checks the server list
```

Use one plugin ID with both kinds when the engine part and the game logic share state and are always on together. Use several plugin IDs under one parent, in one crate, when an admin must be able to turn the game logic off and keep the engine. The `orewyn-plugin-start` and `orewyn-foundation` skills explain the choice.

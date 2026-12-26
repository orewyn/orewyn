# provider template

Preview: this API changes before 0.7.3.

One plugin that provides engine contracts and adds game logic. It provides the two test engine contracts, `test:engine-motion/api` (exclusive) and `test:engine-collision/api` (shared), and it sets the MOTD of the server list.

- `engine/` is the plugin.
- `caller/` is a small plugin that calls both contracts and shows the answers in the server list. The tests of `engine/` load it next to the plugin, because a plugin cannot call its own contracts.

```
cargo orewyn build
cargo orewyn test       # calls each contract and checks the server list
```

Use one plugin ID when the engine part and the game logic share state and are always on together. Use several plugin IDs under one parent, in one crate, when an admin must be able to turn the game logic off and keep the engine. The `orewyn-plugin-start` and `orewyn-provider` skills explain the choice.

# ADR-3528. Plugins allow and deny permissions to single players

## Context

A named permission was only an operator level that the config can move ([ADR-0157](ADR-0157-one-command-registry.md)), so one player could get one command only with an operator level. Admins and plugin authors expect what Bukkit, Spigot and Paper have: plugins register permissions, commands check them, and a permission plugin gives them to players.

## Decision

- Plugins go on registering permissions in the manifest, and `#[orewyn::command]` goes on checking them. The operator level is the default for a player about whom no plugin says anything.
- `host:permissions/write.set` replaces what the calling plugin allows and denies to one player who is online. It has a permission of its own. The entries last until the player leaves.
- An entry is a name, or a prefix up to a `:` or a `.` with `*`, or `*`. The entry that holds the most of a name decides; of two that hold as much, a denial. The order in which plugins set them never counts.
- Commands, their tree and completion, `help` and `has-permission` ask the same table.
- An allowance changes no operator level. A line that a plugin runs for a player ([ADR-0567](ADR-0567-a-plugin-runs-a-command.md)) keeps the player's entries, so `execute run` neither gets round a denial nor gives more.
- What the instance runs at a level of its own runs up to that level whatever is denied: signs, functions, lecterns. So does a line for which a plugin asks a higher level than the player has.
- Orewyn has no groups, no storage of permissions and no command for them. Permission plugins bring these, as on Bukkit.

## Consequences

- A plugin with the permission can let anyone run any plugin command that has a permission, those that change operators included.
- A permission plugin sets the entries at each join. If it fails, its denials are missing until [#3531](https://github.com/orewyn/orewyn/issues/3531).
- Built-in commands and plugin commands of level 0 have no name yet, so no entry reaches them ([#3529](https://github.com/orewyn/orewyn/issues/3529)). Selectors still need operator level 2 ([#3530](https://github.com/orewyn/orewyn/issues/3530)).
- The client asks before a click runs a command that level 0 may not run, also when it is allowed to the player.

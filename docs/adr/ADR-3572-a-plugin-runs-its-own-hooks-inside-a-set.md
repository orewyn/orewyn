# ADR-3572. A plugin runs its own hooks inside a set

## Context

The vanilla game runs the neighbour and shape updates of a block change inside the call that sets the block. A set of a plugin did that for the blocks of the core, and left the hooks of the plugin's own claimed blocks until its running hook had returned. Two observers that face each other then schedule their ticks in the other order. A component cannot be called again while it is in a call, so the host cannot run those hooks from inside the set.

## Decision

- `host:blocks/level` has `hold-reactions` and `next-reaction`. A held change stops at each neighbour change, shape, placing and removing hook of the calling plugin's own blocks. The plugin runs the hook and asks for the next. The chain of neighbour updates is kept while it is stopped, so a change made inside a hook runs in vanilla's order.
- The SDK wraps both in `Level::in_order`, which takes what runs the hooks (`React`). It is opt-in: a handler holds `&mut` to its plugin, so the SDK cannot call the handlers itself.
- Hooks that a held change still has when the call ends wait as other hooks do.

## Consequences

- A change in order costs two calls to the host, and one more for each hook.
- A hook of a block of another plugin, and a change that no plugin holds, still run after the call.

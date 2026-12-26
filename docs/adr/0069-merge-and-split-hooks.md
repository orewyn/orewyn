# 0069. Merge and split hooks pass a plugin's own bytes between copies

Status: accepted

## Context

When regions merge or split, the copies of region-scope plugins end, start or change. A plugin that keeps state in memory loses it unless the host gives it a way to hand the state on. A plugin that keeps its state in components loses nothing.

## Decision

- A region-scope plugin may export the interface `host:scope/region-hooks@0.1.0` (`merge-out`, `merge-in`, `split-out`, `split-in`). Each returns `result<_, string>`. The state is `list<u8>` in the plugin's own serialisation; the host does not read it.
- A merge of B into A: the host calls `merge-out` on B's copy, then `merge-in(source key, bytes)` on A's copy, then drops B's copy. A split of A into A and C: `split-out(target key, sections)` on A's copy (the sections that go to C, 8 bytes each: x then z as little-endian s32), then `split-in(source key, bytes)` on the new copy of C. Many parts are handled in key order.
- Hooks have the same deadlines as other calls. A trap or an error in a hook loses that copy's state only; the merge or split still happens, and the host logs it.
- A plugin without the hooks loses the in-memory state of a copy that ends. The host logs once at start that this is so. Components survive because they belong to the entities.
- The hooks are the host's own contract (`orewyn:contract host`): no plugin provides it to others, and it is not routed by handle.

The bytes are what the save and restore of the hot reload milestone can reuse: a plugin that serialises its state for a merge can serialise it for a save. The hot reload milestone decides whether it adds a hook pair for save or reuses these.

## Consequences

The hook contract is stable at 0.1.0 for the parallel regions milestone only; the hot reload milestone may extend it. Test plugins with and without hooks show the difference (`a_plugin_with_hooks_keeps_its_state_across_a_merge_and_one_without_loses_it`).

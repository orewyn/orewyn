# Events: bands, ranks, conflict reports, the inspector

This guide is for admins and plugin authors. It describes the event pipeline. The design is in [events](../design/events.md); every host event and field is in [the reference](../reference/events.md).

## Bands

Each plugin has a band that its manifest sets: `admin`, `protection`, `gameplay` (the default) or `cosmetic`. In one kind of decision the higher band wins, in that order. Bands never change the precedence of kinds: a cosmetic Override still beats an admin Set. Allow works only in the admin band.

Move a plugin to another band in the config:

```toml
[plugins."acme:motd"]
band = "admin"
```

## Ranks

Two plugins in one band that make the same kind of decision on one field are a conflict. `events.rank` breaks the tie for the whole instance. The first plugin in the list wins:

```toml
[events]
rank = ["acme:lobby", "acme:motd"]
max-child-depth = 16
```

The same list orders the steps of a text pipeline, such as the tab list header, inside one band. Plugins that are not in the list run after the ranked ones, by plugin ID, and the start logs a warning.

## Read a conflict report

An instance that has conflicts does not start. The log (and `orewyn --check-plugins`, which prints the same report and exits without starting) lists each conflict once:

```
error: conflict: test:c/a, test:c/b all use `set` on `motd` of orewyn:status/ping in the gameplay band.
    fix: add them to `events.rank` (the first wins), or move one to another band with `band = "..."` in its [plugins."id"] table
```

It names the event, the field, the kind, the band and every plugin. Apply either fix. The result of the check does not depend on the order of the plugins or of the config keys.

## Login and join

`orewyn:player/login` can be cancelled with a reason; a cancel in the protection band is lifted only by an Allow in the admin band. On a [proxy](clusters.md#plugins), its field `instance` picks the game instance. If a plugin that checks logins fails or times out, logins are refused until you turn the plugin off, and the refusal says which plugin it was. `orewyn:player/join` has the pipeline fields `tab-header` and `tab-footer`; to change them later, a plugin calls `tab-header` of `host:display/write`, which beats what the join set until the plugin takes it away.

## The inspector

```toml
[events.inspector]
enabled = true
path = "logs/events.jsonl"
max-mib = 64
```

One JSON object per line, `"v": 1`. State lines show each event move through raised, deciding, resolved, applying, reacting and done. Decision lines show the plugin, band, field, kind, value and an outcome: `won`, `agreed`, `combined`, `lost` (with why: `lower-kind`, `lower-band`, `lower-rank`, `removed`, …), `dropped` (an apply check named the reason), `timed-out`, `unusable` (a required check answered with something that does not count) or `overran`. Note lines record a chain cut by the depth limit or a deferral. If the writer falls behind, the kernel drops lines, never waits, and says how many it dropped.

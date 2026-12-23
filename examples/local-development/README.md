# Local development

Listens on `127.0.0.1` only, in offline mode, so that you can join under any name without a Mojang account check.

```sh
../../target/release/orewyn
```

- `logs/events.jsonl` shows what each event did ([format](../../docs/reference/events.md)).
- `replays/orewyn.orewynrpl` records every tick. After you stop the instance, run `../../target/release/orewyn replay replays/orewyn.orewynrpl --config orewyn.toml` in this directory ([guide](../../docs/guides/replay.md)).
- The world is the default vanilla overworld, with a shorter view distance.
- Plugins in `plugins/` reload when the file changes ([plugin guide](../../docs/guides/plugins.md)).

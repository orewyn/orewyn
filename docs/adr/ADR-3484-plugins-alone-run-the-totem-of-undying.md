# ADR-3484. Plugins alone run the totem of undying

## Context

Fallow owns the totem of undying ([ADR-3375](ADR-3375-fallow-owns-vanilla-behaviour-and-orewyn-owns-what-enables-it.md)), and `fallow:totem` runs it. The core's totem ([ADR-0488](ADR-0488-the-totem-of-undying.md)) stayed with the switch of [ADR-3379](ADR-3379-plugins-save-the-dying.md) until then.

## Decision

- The core's totem, the part `vanilla:totem` and the manifest key `replaces`, which took nothing else, are removed. What ADR-3379 says of the death events stays.
- A player that a plugin saves with a totem item earns the deed of a used totem, so vanilla's advancement is still granted. The plugin counts the statistic and takes the item.

## Consequences

- Without a plugin a totem saves nobody.
- A manifest that still has `replaces` is refused, so it drops the line.
- A `[plugins]` entry for `vanilla:totem` turns nothing off.

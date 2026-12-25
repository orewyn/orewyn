# i1366. A drive holds the flight

Status: accepted. It replaces the decision of [ADR i1206](i1206-a-mob-s-flight-is-kept-beside-its-drive.md).

## Context

A plugin's mob must fly as the vanilla bee does and swim as the fish do (which use the same number as their lift, [ADR i1261](i1261-fish-have-their-own-mind.md)) ([issue 1366](https://github.com/orewyn/orewyn/issues/1366)). ADR i1206 kept the vertical input beside `Drive`, where plugins cannot reach it, and named a field of `Drive` as the upgrade path.

## Decision

`Drive` has `flight: Option<f32>`, sent in its byte form, and the vanilla minds set it the same way; `MobAction` has no flight of its own. `Walk::fly`, `Drive::flying` and `Walk::lift` hold vanilla's move controls once, for the minds and for plugins. The instance drops the flight of a type that neither flies (only the bee does) nor swims (the fish), so no drive takes gravity from another mob.

Rejected: a second host call to set the flight. It would double the calls of a tick, and the two inputs could disagree.

## Consequences

- A plugin that writes every field of a `Drive` must add `flight`, and a plugin built before this must be built again.
- The other swimmers, such as squid and dolphin, stay where they are put until their movement is built.

The security questions ([standards](../design/security.md)): a plugin sends one more number per drive, checked against `MAX_DRIVE` and for being finite like the others. There is no new listener, packet, file, host import, queue or config key.

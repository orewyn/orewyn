# ADR-0632. An installed plugin keeps its events

## Context

An event ID states only its namespace, so subscribers cannot tell which plugin of the namespace defines it. Under [ADR-0615](ADR-0615-one-plugin-defines-an-event.md) only enabled plugins count. While the definer of an event is off (turned off, not approved or of another role), a plugin of its namespace with no permission can define the event, and the subscribers of the owner trust it.

## Decision

An event is in one installed plugin's manifest. A start or a reload with an event in two is refused, also when one of them is off. We do not add a config key that names the definer: the admin chooses by keeping one plugin installed.

## Consequences

- Two interchangeable plugins that define one event cannot both be installed; turning one off is not enough.
- A proxy plugin and a game plugin in one plugin directory cannot both define one event. One plugin with both roles can.
- A plugin that is off can stop a start, as an enabled one can.

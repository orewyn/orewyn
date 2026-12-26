# ADR-0615. One plugin defines an event

## Context

Subscribers know who an event is from because only its definer raises it, and the definer's apply hook gets the payload. An event ID states only its namespace, so two plugins of one namespace could define one event, and the second would take it over.

## Decision

An event is in one enabled plugin's manifest. A start or a reload with an event in two is refused, as for a component. We do not let the first in ID order win: the plugin that loses would stop raising its own event, without a word to the admin.

## Consequences

Two plugins cannot define one event, also when they come in one package. One defines it, and offers the other a contract if the other needs to cause it.

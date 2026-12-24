# i0670. One address has a share of the metrics places

Status: accepted

## Context

The metrics endpoint has 16 places and no password ([ADR 0250](0250-one-metrics-source-and-a-prometheus-endpoint.md)). One address could hold all of them with silent connections and keep the monitoring out, which breaks the rule of the [security design](../design/security.md) that a limit one peer reaches never costs another.

## Decision

One address holds at most 4 of the 16 places; an IPv6 `/64` counts as one address, as for logins. A connection over the share is closed. The share is fixed, not a config key: a scraper needs one connection at a time.

## Consequences

Filling the endpoint takes 4 addresses. Scrapers behind one proxy or NAT share 4 places; a fifth scrape at the same moment is closed. The proxy that checks who asks, which the [operations guide](../guides/operations.md#metrics) advises, is one address.

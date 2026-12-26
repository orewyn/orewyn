# ADR-0406. One address has a share of the metrics places

## Context

The metrics endpoint has 16 places and no password. One address could hold all of them with silent connections and keep the monitoring out, but a limit one peer reaches must never cost another.

## Decision

One address holds at most 4 of the 16 places; an IPv6 `/64` counts as one address, as for logins. A connection over the share is closed. The share is fixed, not a config key.

## Consequences

- Filling the endpoint takes 4 addresses.
- Scrapers behind one proxy or NAT share 4 places; a fifth scrape at the same moment is closed.

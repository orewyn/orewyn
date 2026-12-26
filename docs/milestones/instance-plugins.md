# Milestone: instance plugins

Status: draft. This file collects requirements for this milestone as the owner states them. The full milestone prompt replaces it.

## Requirements so far

### Status ping event

A plugin can change the status response that a client sees in the server list. The edge raises one event for each status request, before it answers, and sends what the plugins decided. Fields:

| Field | What the client shows | Notes |
|---|---|---|
| MOTD | The description text component | A new value for each request, so a plugin can rotate or time it. The client asks once for each refresh of the server list and shows that one answer, so the text cannot animate while the list stays open. |
| Online players | The left number of the player count | Any number |
| Max players | The right number of the player count | Any number |
| Player sample | The names shown when hovering over the count | Any text for each line, not only real players |
| Version name and protocol | The version text | A protocol number that differs from the client's shows the version name in red instead of the ping bars, the usual way to show a custom "outdated" or error message |

Without a plugin decision, each field keeps the value from the config and the live player count, as in the protocol and status milestone. The merge rule of each field is Value (see [events](../design/events.md)); before the event pipeline, the host of this milestone may apply decisions in plugin load order.

# ADR-2855. A team keeps who reads of its members' deaths

## Context

Vanilla's `deathMessageVisibility` decides who reads that a member of a team died. The instance keeps the teams ([ADR-0742](ADR-0742-the-instance-keeps-the-teams.md)) and sends the death messages, so only it can apply the value.

## Decision

- A team of the instance holds the value, and the save keeps it in vanilla's form.
- The instance filters the chat message of a player's death by it, as vanilla. The death screen and the message for the owner of a tamed mob do not change.
- Plugins read and set it with calls of its own, `death-messages` and `set-death-messages`. `set-team` keeps it.
- A team that one player is shown with `host:display` has no such value.

## Consequences

- Plugins built before these calls run unchanged, and do not reset the value.
- The SDK writes and reads it with one extra call for each team.

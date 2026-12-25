# i1092. The kernel grants the sign editor

Status: accepted

## Context

A client's `sign_update` names any position and any text. Vanilla keeps the player who may edit on the sign's block entity and clears it on a tick when that player walks away.

## Decision

The kernel keeps the open editor by player, not by sign. An update counts only for the sign of the sender's own editor, and it closes that editor. Another player's editor holds a sign only while that player is near it, checked when somebody clicks, so signs need no tick.

## Consequences

The state is bounded by the players online and nothing about it is saved. An editor does not survive a restart or a kernel replay that starts after it was opened.

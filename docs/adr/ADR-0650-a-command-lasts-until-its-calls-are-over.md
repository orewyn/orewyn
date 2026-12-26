# ADR-0650. A command lasts until the calls that belong to it are over

## Context

The answer of a console or RCON command is sent when its event is over, and the level of a player who typed a command holds for lines of the plugin in the same tick ([ADR-0600](ADR-0600-a-plugin-runs-a-line-at-the-sender-s-level.md)). A plugin beside the tick can still be at work then, and handles other things in the same tick.

## Decision

- Each call in the inbox of a plugin may belong to one command. The call with the event of the command does, for the plugin whose command it is. So does the call with the answer of a line or of words that a call of the command asked for.
- The thread of the plugin posts the end of each call behind the changes of that call. A command is over when the ends of all its calls have been taken in, so everything that they said and changed is there.
- RCON gets its answer then. A call that traps, is stopped by its guard or goes with its plugin has ended too.
- A line runs at the level of a command only when the host knows that a call of that command asked for it. The number that a plugin passes is not enough, and neither is the tick. The level is still at most the one that the player has when the line runs, and is gone when they leave.
- At most 64 answers belong to one command. Later ones reach the plugin and belong to no command.
- A command that runs inside another one stays in step with the calls that belong to it.

## Consequences

- An RCON client waits for as long as the plugin works on its command, and no longer than its calls may last.
- A plugin that keeps a sender and runs a line for them from a timer has level 2, also within the same tick.

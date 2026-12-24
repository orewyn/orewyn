# i0405. Save, stop, message and follow over the management protocol

Status: accepted

## Context

A management client saves and stops an instance, sends messages to its players and follows its life ([ADR 0697](0697-the-management-protocol.md)). Behaviour was read from the classes of the vanilla server 26.4.1.

## Decision

- **One save and one stop.** `server/save` and the save of a stop are one function of the kernel; `server/stop` asks for a stop as the `stop` command does. A save is written whole on the tick thread before it answers, so `flush` changes nothing.
- **Served from before the load until after the last save.** The listener starts before the data and worlds load, and stops after the kernel has, so a client hears `started`, and `stopping`, `saving` and `saved` before the close. The load runs with `block_in_place`, so that a runtime with several threads answers meanwhile.
- **Before the start** `server/status` says `started: false`, `rpc.discover` answers and every other method gets vanilla's `Invalid Request`. Vanilla refuses them only until its server object exists and then queues them for its main thread; we refuse until the start has ended.
- **Time.** One task of the listener sends the heartbeat and limits `activity` to one in 30 seconds. The status that a heartbeat carries is asked of the kernel as `server/status` is, so a recording holds one input for each client and heartbeat.
- **Activity** follows a login event of the kernel. Vanilla reports only a login that Mojang authenticated; an instance in offline mode or behind a proxy would then never be active.
- **Heartbeat interval.** `management.status-heartbeat-interval` sets it at the start; a change by a client is not written back, as orewyn never writes its config file.
- **A system message** is a `PlayerCommand`, so it reaches players through a proxy too; the link version goes to 2, and a game instance leaves the message out for a proxy of version 1. A text of more than 32767 bytes is refused, because a client could not read the packet. A wrong `receivingPlayers` is refused: vanilla ignores it and sends to everyone.
- **World upgrade notifications** are not sent: nothing upgrades a whole world while the instance runs.

## Consequences

A later upgrade at start sends the four `world/upgrade_*` notifications. A `save-off` must also stop the periodic `saving` notifications.

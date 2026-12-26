# ADR-0316. The management protocol saves, stops, messages and follows an instance

## Context

A management client saves and stops an instance, sends messages to its players and follows its life ([ADR-0253](ADR-0253-the-management-protocol.md)).

## Decision

- **One save and one stop.** `server/save` and the save of a stop are one function of the kernel; `server/stop` asks for a stop as the `stop` command does. A save is written whole on the tick thread before it answers, so `flush` changes nothing.
- **Served from before the load until after the last save.** The listener starts before the data and worlds load, and stops after the kernel has, so a client hears `started`, and `stopping`, `saving` and `saved` before the close.
- **Before the start** `server/status` says `started: false`, `rpc.discover` answers and every other method gets vanilla's `Invalid Request`, until the start has ended.
- **Time.** One task of the listener sends the heartbeat and limits `activity` to one in 30 seconds. The status of a heartbeat is asked of the kernel as `server/status` is, so a recording holds one input for each client and heartbeat.
- **Activity** follows a login event of the kernel, so offline mode and instances behind a proxy report it too, unlike vanilla.
- **Heartbeat interval.** `management.status-heartbeat-interval` sets it at the start. A change by a client is not written back, as orewyn never writes its config file.
- **A system message** is a `PlayerCommand`, so it reaches players through a proxy too. A text of more than 32767 bytes is refused, because a client could not read the packet. A wrong `receivingPlayers` is refused, where vanilla sends to everyone.
- **World upgrade notifications** are not sent.

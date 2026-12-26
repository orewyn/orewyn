# ADR-0468. The cluster shares bans and operators through the service instance

## Context

A ban or operator set on one game instance has to hold on the others. Each instance checks logins without waiting for the network, also while the service instance is away.

## Decision

- A game instance with `cluster.service` shares its operators, player bans and address bans. It keeps the four vanilla files and checks its own copy. The whitelist stays per instance.
- Each entry is one key of the service storage: `access/op/<uuid>`, `access/ban/<uuid>` or `access/ip/<address>`. The value is the entry as the vanilla file has it, or `null` once removed, so a removal reaches an instance that was away.
- A change is written through the outbox with epoch 0: the write that arrives last counts.
- On each link, after the writes that waited, a game instance asks for the shared entries. The service instance sends all of them, then the value of each shared key that is written, as it is at the moment of sending.
- Then the game instance writes the entries that only it has, so the files of a server that joins a cluster are shared. Where both have an entry or a removal, the service's wins.
- An instance that takes an entry writes its file, tells its management clients, disconnects a player who is now banned and gives players their new operator level.
- Security: only instances with certificates of the cluster link, and a message is at most 8 MiB. A link that falls 1,024 writes behind ends. An entry that does not parse, such as an operator level above 4, is refused and logged. Logs hold keys, never values.

## Consequences

- Two quick changes to one entry can show the older value for a moment on the instance that made them.
- A replay does not have the changes that came from other instances.
- While the service is away, a change holds where it was made and reaches the others later.
- A change made by editing a file of a stopped instance is lost if the service has that entry or its removal.
- An instance that was away and changes an entry that another changed meanwhile wins, as its write arrives last.
- An instance killed between a change and its write to the outbox does not share it; a removal lost so comes back with the next link.
- The service keeps a row for every entry that was ever removed.

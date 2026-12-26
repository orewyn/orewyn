# i1128. The cluster shares bans and operators through the service instance

Status: accepted

## Context

A ban or an operator set on one game instance has to hold on the others ([cluster services milestone](../milestones/cluster-services.md)). Each instance has its own vanilla files and checks logins without waiting for the network, also while the service instance is away.

## Decision

- A game instance with `cluster.service` shares its operators, player bans and address bans. It keeps the four vanilla files and checks its own copy. The whitelist stays per instance.
- Each entry is one key of the service storage: `access/op/<uuid>`, `access/ban/<uuid>` or `access/ip/<address>`. The value is the entry as the vanilla file has it, or `null` once it is removed, so that a removal reaches an instance that was away.
- A change is written through the outbox with epoch 0: the write that arrives last counts.
- A game instance asks for the shared entries on each link, after the writes that waited. The service instance then sends all of them, and from then on the value of each shared key that is written. It sends the value that the key has at that moment, so links that are told out of order end with the newest.
- After those, the game instance writes the entries that only it has, so the files of a server that joins a cluster are shared. Where both have an entry or a removal, the service's wins.
- An instance that takes an entry writes its file, tells its management clients, disconnects a player who is now banned and gives players their new operator level.
- `orewyn:service-storage` gains `keys` by prefix in its native form. The link protocol is version 10.

## Security

The [questions of security.md](../design/security.md#before-you-merge-a-change):

- Largest input: a link message of 8 MiB at most, only between instances with certificates of the cluster.
- Cost to a peer: a game instance can write any key already. Each shared write is sent once to each link; a link that falls 1,024 behind ends.
- Silence: the link's handshake and idle timeouts.
- Panics: entries are read by `serde_json`; one that is none, such as an operator level above 4, is refused and logged.
- Default: nothing to configure. A game instance already trusts its service instance with player data.
- Logs: keys of refused writes, which hold a UUID or a banned address. No value is logged.

## Consequences

- Two changes to one entry in quick succession can show the older value for a moment on the instance that made them, until the service's answer to the second arrives.
- A replay does not have the changes that came from other instances.
- A ban reaches a linked instance in a moment. While the service is away, it holds where it was given and reaches the others later.
- A change made by editing a file of a stopped instance is lost if the service has that entry or its removal.
- An instance that was away and changes an entry that another changed meanwhile wins, as its write arrives last.
- An instance that is killed between a change and its write to the outbox, a moment, does not share that change; a removal lost so comes back with the next link.
- The service keeps a row for every entry that was ever removed.

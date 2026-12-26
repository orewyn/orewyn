# i1075. Providers of cluster-scope contracts run on the service instance

Status: accepted. Built.

## Context

A cluster-scope contract lets game instances share the state of one plugin ([cluster services milestone](../milestones/cluster-services.md)). No design text said which instance runs its provider. [ADR i0274](i0274-service-instance-and-its-storage.md) keeps plugins off the service instance, and a manifest knows only the roles `game` and `proxy`.

Since then a proxy has shown that the plugin host runs without worlds or players ([ADR i0269](i0269-plugins-on-a-proxy.md)), so a host on the service instance is the same work a second time, not a new runtime.

## Decision

- **The provider runs on the service instance**, at instance scope, so there is one copy for the whole cluster. Its calls run one at a time, as on a single instance.
- **The role `service` decides that.** It is a third role in the manifest, beside `game` and `proxy`, and follows the rule of ADR i0269: a service instance loads the plugins that list it. This replaces "no plugin" in ADR i0274. A service instance still starts no world and no game port, and raises no host event.
- **Callers are plugins on the game instances.** A call goes over the link that the game instance already holds. It returns a ticket, and the result arrives in a later tick as a message, as that of a job does ([ADR i0507](i0507-jobs-run-plugin-code-beside-the-tick.md)). A recording keeps the result, so a replay calls nothing.
- **Arguments and results are plain values.** A handle means something on one instance only, so a call of a function that takes or returns one is refused. A player is named by UUID.
- **A plugin calls through `host:cluster/services`** with the contract, the function and the plain values as bytes, so a caller needs no bindings of the contract. The contract is one that a plugin defines, never one of the platform.
- **The host does not repeat a call.** With no link, a call fails at once. When the link ends before the answer, the caller gets a different error, because the provider may have run the call. Writes that must arrive once go through the outbox ([#278](https://github.com/orewyn/orewyn/issues/278)). #277 does not wait for it.
- **Lasting state goes into the plugin database** ([ADR 0241](0241-the-database-is-a-host-service.md)), configured on the service instance. Memory survives a reload and a trap through the save hooks, but not a restart of the process. A provider gets no access to `orewyn:service-storage`, which holds the players' data.
- **The caller asks for each contract** in `permissions.cluster-services`, by its name, and the admin approves it under that name. The service instance checks that the contract is one that a loaded plugin provides at cluster scope, and refuses any other call.

## Alternatives

- **The provider on every game instance, over shared storage in the service.** Each provider would have to handle writers that race, and "one provider" would mean something else than at instance scope. A plugin that wants this can have it today: the plugin database is shared and has transactions.
- **The provider on one game instance that the service picks.** Its memory is lost or split when that instance leaves, and a choice of leader comes before failover exists (failover milestone).
- **The provider on a proxy.** A cluster runs two or more proxies, so this has the problem of the first alternative.

## Consequences

- A provider is written like any other: no locks and no merge of states.
- The service instance is the one place that every cluster call passes. While it is down the calls fail and the game goes on, as for all it keeps. Its one tick loop bounds the calls of the cluster; a contract that needs more keeps its data in the plugin database and reads it on each game instance.
- A service instance with plugins compiles and runs them, so it needs their folder, approvals and memory. With none it stays as it is.
- Plugins now run beside the players' data. They stay in the sandbox and under the deadlines of every plugin, and the links and the storage do not run on the tick loop, so a slow provider delays only cluster calls.
- A call and an answer are at most 256 KiB. A plugin has at most 16 calls open, a link 256, and the service instance keeps 1024 that wait; what is over is answered as unavailable or ends the link. The [review record of security.md](../design/security.md#review-record) answers its questions.

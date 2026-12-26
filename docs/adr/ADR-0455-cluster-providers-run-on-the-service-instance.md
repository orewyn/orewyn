# ADR-0455. Providers of cluster-scope contracts run on the service instance

## Context

A cluster-scope contract lets game instances share the state of one plugin. A provider on every game instance must handle racing writers, one on a game instance is lost when it leaves, and a cluster has several proxies.

## Decision

- The provider runs on the service instance, at instance scope: one copy for the whole cluster, whose calls run one at a time.
- The manifest role `service`, beside `game` and `proxy`, decides it: a service instance loads the plugins that list it ([ADR-0295](ADR-0295-plugins-on-a-proxy.md)). It starts no world and no game port, and raises no host event.
- Callers are plugins on game instances. A call goes over the link the game instance holds. It returns a ticket, and the result arrives in a later tick as a message ([ADR-0355](ADR-0355-jobs-run-plugin-code-beside-the-tick.md)). A recording keeps the result, so a replay calls nothing.
- Arguments and results are plain values. A handle means something on one instance only, so a function that takes or returns one is refused. A player is named by UUID.
- A plugin calls through `host:cluster/services` with the contract, function and values as bytes. The contract is one that a plugin defines, never one of the platform.
- The host does not repeat a call. With no link a call fails at once. When the link ends before the answer, the caller gets a different error, because the provider may have run the call.
- Lasting state goes into the plugin database ([ADR-0171](ADR-0171-the-database-is-a-host-service.md)), configured on the service instance. Memory survives a reload and a trap through the save hooks, not a restart. A provider gets no access to the service storage, which holds the players' data.
- The caller asks for each contract by name in `permissions.cluster-services`, and the admin approves it under that name. The service instance refuses a contract that no loaded plugin provides at cluster scope.
- A call and an answer are at most 256 KiB. A plugin has at most 16 calls open and a link 256, and the service instance keeps 1024 waiting; what is over is answered as unavailable or ends the link.

## Consequences

- While the service instance is down, calls fail and the game goes on. Its one tick loop bounds the calls of the cluster.
- A service instance with plugins needs their folder, approvals and memory.
- Plugins run beside the players' data. They stay in the sandbox and under the deadlines of every plugin, and links and storage do not run on the tick loop.

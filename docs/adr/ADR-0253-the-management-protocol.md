# ADR-0253. orewyn serves vanilla's management protocol

## Context

Panels are written for the Minecraft Server Management Protocol, JSON-RPC 2.0 over WebSocket with a secret.

## Decision

- **Origin.** As vanilla 26.4.1: a client with `Authorization: Bearer <secret>` is not asked for an `Origin`. A secret in `Sec-WebSocket-Protocol: minecraft-v1,<secret>` needs an `Origin` of `allowed-origins`, else it gets 401, so an empty list lets no such client in. Origins are compared exactly.
- **Secret.** It comes from `OREWYN_MANAGEMENT_SECRET`, `management.secret` or `management.secret-file`. An instance with the protocol on and no secret does not start: orewyn does not write to its config file, and a logged secret would reach every log collector.
- **Certificate.** PEM only (`tls-certificate`, `tls-key`), not vanilla's PKCS12 keystore, which would add a parser and old ciphers.
- **Port.** 25585, not vanilla's random port, so it can be written into a panel and a firewall.
- **Methods.** One table holds each method's name, parameter, result and handler. `rpc.discover` is made from it, and each entry is checked against vanilla's `json-rpc-api-schema.json`.
- **Errors.** The codes, messages and `data` of vanilla, except that the `data` of a parse error is the text of our parser, and single-quoted or unquoted keys are a parse error.
- **Limits.** 64 KiB for a message, 10 seconds for the handshake, 16 clients, 64 connections before the secret is shown, 64 requests in a batch, 4 waiting answers for each client, 10 seconds for a write, a ping every 30 seconds with a drop after 90 silent ones, and the guard of RCON for wrong secrets.
- **Kernel.** A call is `Input::Management` of a tick, so a replay needs no network.
- **Libraries.** `tokio-tungstenite` does the WebSocket. The message reader is `orewyn::net::jsonrpc`, so that it can be fuzzed without the instance.

## Consequences

An admin who moves from vanilla makes PEM files and renames the keys.

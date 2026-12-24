# 0697. The management protocol

Status: accepted

## Context

Vanilla serves the Minecraft Server Management Protocol: JSON-RPC 2.0 over WebSocket, with a secret. Panels are written for it, so orewyn serves the same one. Its behaviour was recorded on the vanilla server 26.4.1 and read from its classes.

## Decision

- **Origin.** As vanilla 26.4.1: a client with `Authorization: Bearer <secret>` is not asked for an `Origin`. The wiki's rule holds only for a secret in `Sec-WebSocket-Protocol: minecraft-v1,<secret>`: without an `Origin` of `allowed-origins` it gets 401, and an empty list lets no such client in. Origins are compared exactly.
- **Secret.** Vanilla makes one and writes it into `server.properties`. orewyn does not write to its config file, and a secret in a log would be one in every log collector, so an instance with the protocol on and no secret does not start. It comes from `OREWYN_MANAGEMENT_SECRET`, `management.secret` or `management.secret-file`.
- **Certificate.** PEM only (`tls-certificate`, `tls-key`), not vanilla's PKCS12 keystore. `rustls` reads PEM, the cluster certificates are PEM ([ADR 0164](0164-cluster-certificates.md)), and PKCS12 would add a parser and old ciphers. `openssl pkcs12` converts a keystore.
- **Port.** 25585, not vanilla's random port: a fixed one can be written into a panel and a firewall.
- **Methods.** One table holds each method's name, parameter, result and handler. `rpc.discover` is made from it, and a test compares each entry with vanilla's `json-rpc-api-schema.json`.
- **Errors.** The codes, messages and `data` of vanilla. Two differ: the `data` of a parse error is the text of our parser, and single-quoted or unquoted keys, which vanilla's lenient parser reads and then refuses as a bad request, are a parse error.
- **Limits.** Vanilla's 64 KiB for a message and 10 seconds for the handshake. Also 16 clients, 64 connections before the secret is shown, 64 requests in a batch, 4 waiting answers for each client, 10 seconds for a write, a ping every 30 seconds with a drop after 90 silent ones, and the guard of RCON for wrong secrets.
- **Kernel.** A call is `Input::Management` of a tick, so a replay needs no network.
- **Libraries.** `tokio-tungstenite` does the WebSocket. The message reader is `orewyn::net::jsonrpc`, so that it can be fuzzed without the instance.

## Consequences

Later methods are rows of the table and variants of `ManagementCall`. Notifications push into the queue of each client. An admin who moves from vanilla makes PEM files and renames the keys.

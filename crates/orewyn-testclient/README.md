<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="Orewyn" src="../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn-testclient

Purpose: a Java Edition client on the generated codecs, in the client direction. Integration tests use it, and the swarm of the tests builds on it.

`orewyn` re-exports the crate as `orewyn::tools::testclient`, behind its `testclient` feature.

Public API:

- `TestClient::connect(addr)`, then `status()`, or `login(name, join)`, `configure(None)` and `join()`; `join_offline(name)` does the last three.
- Raw access (`send_raw`, `send_packet`, `recv_packet`) for bad-input tests.

Must not depend on: `orewyn`, or any crate of the workspace but `orewyn-net`, `orewyn-protocol` and `orewyn-shared`. It is the one place outside `orewyn::protocol` and `orewyn::edge` that knows Java packet types ([ADR-0005](../../docs/adr/ADR-0005-one-protocol-variant-behind-the-edge.md)).

`TestClient::next_seen` and `seen_for` read world changes and system messages after the join. The `dump_capture` example of `orewyn` prints the packets of a capture.

Neutral methods for scripted behaviours, so `orewyn::tools::swarm` never names a packet: `join_offline`, `pump_play` (reads play packets, answers keep-alives and chunk batches), `send_named` (`SEND_NAMES`), `status_and_ping`, and the codec check (`verify_codecs`, `check_frame`): every received frame decodes and encodes again to the same bytes.

A wait with a time limit (`next_seen`, `others_for`, `wait_for_chunks` and the like) puts only the read under the limit. The answers that the client writes on its own always go out whole, so a test can send again after a wait that ran out. Do not put a timeout of your own around a call that writes: a write that is dropped ends the connection.

`TestClient::move_to(x, y, z)` sends a position packet.

The client decodes `level_chunk_with_light` into the chunk model and answers each chunk batch. `chunk_positions`, `view_center`, `block_at`, `biome_at`, `light_at` and `wait_for_chunks` read what it holds. Light is read as a client reads it: above the highest sky light layer of a packet is open sky, fully lit. A batch is answered once, at the rate of `set_chunk_rate` (9 chunks per tick by default); `pump_play` counts the moves by the server in `teleports`.

What the client sees of other players (`others_for`), the sneak key, sprint and glide commands, and received custom payloads.

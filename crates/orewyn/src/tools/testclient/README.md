<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../../../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="orewyn" src="../../../../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn::tools::testclient

Purpose: a Java Edition client on the generated codecs, in the client direction. Integration tests use it, and the 0.0.5 benchmark tool builds on it.

Public API:

- `TestClient::connect(addr)`, then `status()`, `login_offline(name)`, `login_online(...)`, `play_loop(...)`.
- Raw access (`send_raw`, `send_packet`, `recv_packet`) for bad-input tests.

Must not depend on: `orewyn::edge`, `orewyn`. It is the one crate outside `orewyn::protocol` and `orewyn::edge` that knows Java packet types ([ADR 0006](../../../../../docs/adr/0006-one-protocol-variant-behind-the-edge.md)).

Since 0.0.3: `TestClient::next_seen` and `seen_for` read world changes and system messages after the join. The `dump_capture` example prints the packets of a capture.

Since 0.0.5: neutral methods for scripted behaviours, so `orewyn-bench` never names a packet: `join_offline`, `pump_play` (reads play packets, answers keep-alives and chunk batches), `send_named` (`SEND_NAMES`), `status_and_ping`, and the codec check (`verify_codecs`, `check_frame`): every received frame decodes and encodes again to the same bytes.

Since 0.0.6: `TestClient::move_to(x, y, z)` sends a position packet.

Since 0.1.0: the client decodes `level_chunk_with_light` into the chunk model and answers each chunk batch. `chunk_positions`, `view_center`, `block_at`, `biome_at`, `light_at` and `wait_for_chunks` read what it holds. Light is read as a client reads it: above the highest sky light layer of a packet is open sky, fully lit. A batch is answered once, at the rate of `set_chunk_rate` (9 chunks per tick by default); `pump_play` counts the moves by the server in `teleports`.

Since 0.2.0: what the client sees of other players (`others_for`), the sneak key, sprint and glide commands, and received custom payloads.

# 0022. Capture traffic from the vanilla server to the test client

Status: accepted

## Context

The milestone asks to record traffic between a vanilla client and a vanilla server once, and to check that every captured packet decodes and encodes again to the same bytes. A vanilla client needs a display and a Microsoft account, so it cannot run in an automated task. Captured traffic is Mojang's data, so it cannot be committed (ADR 0012).

## Decision

- `cargo xtask capture --accept-eula` runs the vanilla server jar from `extract-data` in offline mode on localhost, and connects orewyn's test client to it through every state: status and ping, then login, configuration and some seconds of play.
- The test client records every frame it receives, after decompression, tagged with its state, in a small file format of orewyn's own (`OREWCAP1`). The file goes to `data/vanilla/<version>/captures/`, which git ignores.
- The capture test re-encodes each clientbound packet and compares the bytes. Without a capture, it prints a note and passes, as the packet ID check of codegen does without the packets report.
- Running the vanilla server needs the Minecraft EULA. The task refuses to run unless the person passes `--accept-eula`.

## Consequences

- Clientbound packets are real vanilla bytes, including chunks, entity data and the full configuration exchange.
- Serverbound packets come from the test client, so the capture checks only clientbound packets. Serverbound coverage rests on the property tests and the manual check with a real client.
- Each developer records their own capture; there is no shared fixture.

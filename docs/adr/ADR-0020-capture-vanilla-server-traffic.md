# ADR-0020. Capture traffic from the vanilla server to the test client

## Context

Captured packets must decode and re-encode to the same bytes, but a vanilla client needs a display and a Microsoft account, and captured traffic is Mojang's data.

## Decision

- `cargo xtask capture --accept-eula` runs the vanilla server jar in offline mode on localhost and connects the test client through status and ping, login, configuration and play. It refuses to run without `--accept-eula`.
- The test client records every frame it receives, after decompression and tagged with its state, in orewyn's format `OREWCAP1`, under `data/vanilla/<version>/captures/`, which is not committed.
- The capture test re-encodes each clientbound packet and compares the bytes. Without a capture it prints a note and passes.

## Consequences

Only clientbound packets are checked against vanilla bytes; serverbound coverage rests on property tests and a manual check with a real client. Each developer records their own capture.

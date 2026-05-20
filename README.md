# paperanywhere-proto

Wire types shared between the [paperanywhere backend](https://github.com/paperanywhere/backend) and [firmware](https://github.com/paperanywhere/firmware).

This crate is the **single source of truth** for:

- `ServerMsg` / `DeviceMsg` — the WebSocket protocol between backend and device, with `event_id` correlation for the receipt audit trail.
- `ProvBlob` — the 4 KB binary format flashed to the `prov` partition (or carried in `wifi.conf`) for first-boot provisioning. Includes a CRC32 + fixed-offset layout so the firmware can parse it without allocating.
- `ColorMode` / `PackingKind` — panel capability descriptors that drive the image-pipeline branch on the backend and the SPI byte stream on the firmware.
- `PowerPolicy` / `DeviceConfig` — runtime device config pushed over WS.
- Strongly-typed id newtypes: `UserId`, `ProjectId`, `DeviceId`, `EventId`, `ImageId` (all ULID-backed, serialize transparently).

## `no_std` + `alloc`

The crate is `no_std`-compatible by default — the firmware (`paperanywhere/firmware`, esp-rs no_std) consumes it the same way the backend (std) does. Pass `default-features = false` if you're consuming from a no_std project:

```toml
paperanywhere-proto = { git = "https://github.com/paperanywhere/proto", default-features = false }
```

Backend / std consumers can use the default `std` feature.

## Versioning

This crate moves in lockstep with the protocol. Both backend and firmware should pin to the **same git rev** in production builds — a schema change typically requires both consumers to be redeployed/reflashed.

For local sibling-checkout dev, override with a path dep:

```toml
paperanywhere-proto = { path = "../paperanywhere-proto", default-features = false }
```

## Tests

```bash
cargo test                        # std build
cargo test --no-default-features  # no_std build (firmware mode)
```

## License

Dual-licensed under MIT or Apache-2.0, at your option.

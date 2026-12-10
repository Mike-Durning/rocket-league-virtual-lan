# Third-party components

Our application/server source is MIT OR Apache-2.0. Cargo.lock pins the complete dependency graph; `cargo run -p xtask -- inventory` emits names, versions, license expressions and repository links. Review and ship the applicable complete notices for release payloads.

| Component | Purpose | Native boundary |
|---|---|---|
| egui / eframe / wgpu | Native Rust GUI and rendering | Windows graphics APIs/drivers |
| Tokio / Axum / reqwest / rustls | Runtime, community API and HTTPS | AWS-LC TLS/QUIC; upstream ring also linked by relay server/ACME |
| iroh / iroh-relay | Authenticated QUIC, NAT traversal and relay | Approved native crypto primitives |
| tokio-tungstenite | Read-only local Rocket League Stats API WebSocket | Rust |
| redb | Embedded community database | Rust |
| Windows bindings / windows-service / tray-icon | Native integration | Windows system libraries |
| sha2 / ed25519-dalek / zip / flate2 / image | Integrity, signatures, bounded imports and previews | Rust implementations selected where configurable |
| OpenVPN tap-windows6 | Virtual Ethernet adapter | Separately distributed signed Windows driver |

The project owner explicitly approved ring as an additional native cryptography exception on 2026-10-24, retaining unmodified upstream iroh. Inspect `cargo tree -i ring` when updating dependencies. TLS/QUIC providers used by our application are explicitly configured for AWS-LC.

TAP is GPL-2.0; its interface header also has an MIT option. Ship its applicable notices and the corresponding source for the exact distributed driver. The driver package is a release input and is not silently fetched or installed by build/test commands. Source: https://github.com/OpenVPN/tap-windows6 .

Rocket League and community maps are not included under our code license. Catalog attribution is retained and community operators control permitted entries. This independent project is not affiliated with or endorsed by Psyonix/Epic Games.

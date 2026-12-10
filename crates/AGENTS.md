# Shared libraries

Follow the [workspace guidance](../AGENTS.md). The protocol crate defines shared operations. The engine routes them to capabilities owned by the map, transport, community, platform and distribution libraries.

Run `cargo test -p PACKAGE --locked` for the changed library. Its domain and integration tests should pass. Use the [architecture guide](../ARCHITECTURE.md) to trace callers across packages.

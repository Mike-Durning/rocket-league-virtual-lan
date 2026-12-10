# Versioned contracts

The local application API is version 2. The peer, broker, invite and release contracts retain their independent version gates. The CLI, MCP adapter, native frontend and paired browser map operations to the same tagged command and result types. Future incompatible changes require an explicit version change and migration notes.

The engine accepts a local named pipe per user and canonical profile on Windows and a profile-owned Unix socket on Unix. A big-endian u32 length prefixes each JSON frame. Requests and peer control have a 2 MiB limit. Snapshot responses allow 16 MiB. One-shot calls carry a request UUID. Subscribers receive coalesced views. Job results and draft revisions remain available across client disconnects. Running `rl-cli mcp` exposes the operation catalog over newline-delimited JSON-RPC stdio. The adapter accepts first-call stateless MCP 2026-07-28 metadata and the 2025-06-18 initialize handshake.

The paired browser sends same-origin commands and receives a bounded stream over loopback. Reload and observation leave a stopped engine alone. An explicit browser Start selects the same native profile and saved startup mode. Broker IPC is a separate 16 KiB channel with owner/SYSTEM access controls, remote-client rejection, executable validation and role-specific operations.

`list_jobs` without arguments returns up to 32 summaries newest first. If the response includes `next_cursor`, pass it as `cursor` in the next `list_jobs` request. The continuation uses an ordered key that stays valid across newer insertions and engine restarts. Every retained read or unread job is available regardless of the tray filter. Use `get_job` for its full result or `mark_job_read` to acknowledge it. These reads leave a stopped profile stopped.

Peer QUIC authenticates the host endpoint and validates room/version/access secret before allocating a room slot. Eight members maximum, host slot zero, unique identities and slots. The host authoritatively broadcasts state. Bounded datagrams carry fragmented Ethernet frames with a room-specific subnet filter; reassembly expires after 100 ms and allows 64 incomplete frames. Map streams serve only manifest-listed paths with declared size/hash checks. Control streams have higher priority than asset streams. Gameplay datagrams use an independent bounded path; memory/latency behavior under sustained network impairment still requires qualification.

Community mutation authentication signs method, path, one-use nonce and body digest with the app Ed25519 identity. Nonces expire in 30 seconds. API bodies are bounded; catalogs and room lists have entry limits. Server state persists in redb. Friends update paired records in one write transaction and preserve blocks belonging to another identity. Public listing expiry is independent of peer liveness.

Release envelopes sign the exact serialized payload string with the publisher Ed25519 key. Validate product/platform/protocol, complete allowlisted component set, HTTPS URLs, size/hash, stable version, monotonic sequence and expiry. A community cannot change the compiled publisher trust root. Activation retains a previous healthy version and the highest observed sequence after rollback.

Match observation is separate from network/map readiness. The optional documented Stats API must be enabled before the game starts. Only local read-only WebSocket events are consumed; an identified live match on the prepared arena may set match observed. A map-load log alone does not establish match participation. Documentation: https://www.rocketleague.com/developer/stats-api?lang=en .

Recovery journals fingerprint the game executable as an update indicator. A changed build blocks restoration of still-modified packages; already-restored originals need no write. Package hashes independently preserve external changes. Launcher verification and explicit review are required for unresolved version conflicts.

Connectivity diagnostics probe local UDP binding and, when configured, relay reachability. They explicitly require another participant to establish the full peer/game path. Cached community configuration preserves the selected relay across launches. Control/frame disconnect events carry an internal connection generation so old connection events cannot remove a rejoined member.

An explicitly configured relay_quic_bind adds the iroh QUIC address-discovery listener on UDP 7842. It inherits relay TLS. Native clients use this default port to obtain reflexive addresses for NAT traversal; HTTPS relay traffic remains a separate fallback path.

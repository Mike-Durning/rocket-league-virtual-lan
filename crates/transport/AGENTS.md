# AGENTS.md: transport

## 1. Identity & Context
Follow the [parent guidance](../AGENTS.md). Role: Encrypted room admission, map synchronization and Ethernet forwarding. Scope: this domain's contracts and effects only.

## 2. Invariants & Constraints
Eight members maximum. Bound all queues, datagrams and reassembly. No implicit public relay, packet logging or general LAN access. Performance is mandatory. Use tracing; expose library APIs through lib.rs; keep intent-scoped source files normally below 200 lines.

## 3. Component Architecture
`src/` owns production behavior; source-level AGENTS.md lists components. Contract/recovery/network tests stay with their owner or in tests/.

## 4. Data Flow (Inbound/Outbound)
- Input: Explicit endpoint/relay configuration, invite, session commands and TAP frames.
- Processing: Authenticate Hello; assign unique slots; prioritize control/datagrams; verify reliable map streams.
- Output: Authoritative room snapshots, verified map events, metrics and filtered Ethernet frames.

## 5. Typical AI Task Patterns
Preserve the runtime boundaries in ARCHITECTURE.md. Update module context and data flow with structural changes; run applicable behavior tests and workspace checks. Report unverified external integration honestly.

Run `cargo test -p rl-transport --locked`. The package and its integration tests should pass.

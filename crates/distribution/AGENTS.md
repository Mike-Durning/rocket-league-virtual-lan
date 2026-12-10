# AGENTS.md: distribution

## 1. Identity & Context
Follow the [parent guidance](../AGENTS.md). Role: Installer, signed updates and independent launch recovery. Scope: this domain's contracts and effects only.

## 2. Invariants & Constraints
Community servers cannot authorize binaries. Never update during a room/game transaction. Retain previous healthy release and anti-replay sequence. Performance is mandatory. Use tracing; expose library APIs through lib.rs; keep intent-scoped source files normally below 200 lines.

## 3. Component Architecture
`src/` owns production behavior; source-level AGENTS.md lists components. Contract/recovery/network tests stay with their owner or in tests/.

## 4. Data Flow (Inbound/Outbound)
- Input: Explicit setup payloads or publisher-signed metadata and components.
- Processing: Validate trust/expiry/sequence -> bounded stage/hash -> defer for game/transactions -> atomic activate -> health/rollback.
- Output: Side-by-side protected versions, activation journal and supervised desktop process.

## 5. Typical AI Task Patterns
Preserve the runtime boundaries in ARCHITECTURE.md. Update module context and data flow with structural changes; run applicable behavior tests and workspace checks. Report unverified external integration honestly.

Run `cargo test -p rl-distribution --locked`. The package and its integration tests should pass.

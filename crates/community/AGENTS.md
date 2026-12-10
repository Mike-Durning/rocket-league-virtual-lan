# AGENTS.md: community

## 1. Identity & Context
Follow the [parent guidance](../AGENTS.md). Role: Self-hosted directory, app identities/social state, catalog and optional relay. Scope: this domain's contracts and effects only.

## 2. Invariants & Constraints
No application update authority. Friends preserve another identity's block. Keep OAuth/TLS secrets server-side. Public operation needs bounded load and bandwidth controls. Performance is mandatory. Use tracing; expose library APIs through lib.rs; keep intent-scoped source files normally below 200 lines.

## 3. Component Architecture
`src/` owns production behavior; source-level AGENTS.md lists components. Contract/recovery/network tests stay with their owner or in tests/.

## 4. Data Flow (Inbound/Outbound)
- Input: HTTPS directory requests, signed mutations, OAuth callback and explicit operator config.
- Processing: Consume one-use challenges, authorize mutations, persist in redb, expire room listings, moderate.
- Output: Bounded directory/catalog/friend responses and configured relay service.

## 5. Typical AI Task Patterns
Preserve the runtime boundaries in ARCHITECTURE.md. Update module context and data flow with structural changes; run applicable behavior tests and workspace checks. Report unverified external integration honestly.

Run `cargo test -p rl-community --locked`. The package and its integration tests should pass.

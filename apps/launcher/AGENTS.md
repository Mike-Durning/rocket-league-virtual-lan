# AGENTS.md: launcher

## 1. Identity & Context
Follow the [parent guidance](../AGENTS.md). Role: Independent stable bootstrap and versioned update supervisor. Scope: this domain's contracts and effects only.

## 2. Invariants & Constraints
Preserve recovery when a versioned desktop/launcher/broker fails. A forwarded second instance must not trigger rollback. Performance is mandatory. Use tracing; expose library APIs through lib.rs; keep intent-scoped source files normally below 200 lines.

## 3. Component Architecture
`src/` owns production behavior; source-level AGENTS.md lists components. Contract/recovery/network tests stay with their owner or in tests/.

## 4. Data Flow (Inbound/Outbound)
- Input: OS launch/deep link, protected activation state and publisher feed.
- Processing: Run the selected version, monitor health, fetch signed changes when idle, request broker activation/rollback.
- Output: Healthy desktop or recoverable failure; no direct privileged replacement.

## 5. Typical AI Task Patterns
Preserve the runtime boundaries in ARCHITECTURE.md. Update module context and data flow with structural changes; run applicable behavior tests and workspace checks. Report unverified external integration honestly.

Run `cargo check -p rl-launcher --locked` to verify this entry point builds. Use the [local verification procedure](../../docs/BUILDING.md#local-verification) for its dependencies.

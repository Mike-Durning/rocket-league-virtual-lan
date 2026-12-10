# AGENTS.md: broker

## 1. Identity & Context
Follow the [parent guidance](../AGENTS.md). Role: Windows service composition and worker entry. Scope: this domain's contracts and effects only.

## 2. Invariants & Constraints
No gameplay packet processing in the service. Validate protected configuration and installed caller roles. Performance is mandatory. Use tracing; expose library APIs through lib.rs; keep intent-scoped source files normally below 200 lines.

## 3. Component Architecture
`src/` owns production behavior; source-level AGENTS.md lists components. Contract/recovery/network tests stay with their owner or in tests/.

## 4. Data Flow (Inbound/Outbound)
- Input: SCM service events or supervisor worker arguments.
- Processing: Initialize service tracing, supervise versioned worker, dispatch narrow broker protocol.
- Output: Privileged broker listener and clean stop/recovery.

## 5. Typical AI Task Patterns
Preserve the runtime boundaries in ARCHITECTURE.md. Update module context and data flow with structural changes; run applicable behavior tests and workspace checks. Report unverified external integration honestly.

Run `cargo check -p rl-broker --locked` to verify this entry point builds. Use the [local verification procedure](../../docs/BUILDING.md#local-verification) for its dependencies.

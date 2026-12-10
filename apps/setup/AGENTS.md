# AGENTS.md: setup

## 1. Identity & Context
Follow the [parent guidance](../AGENTS.md). Role: Explicit installation/repair/uninstall UI. Scope: this domain's contracts and effects only.

## 2. Invariants & Constraints
Builds/tests never install. Preserve user map data and recovery conflicts. Only the original explicit setup action elevates. Performance is mandatory. Use tracing; expose library APIs through lib.rs; keep intent-scoped source files normally below 200 lines.

## 3. Component Architecture
`src/` owns production behavior; source-level AGENTS.md lists components. Contract/recovery/network tests stay with their owner or in tests/.

## 4. Data Flow (Inbound/Outbound)
- Input: User-selected payload/driver path and original user SID/data directory.
- Processing: Present setup, explicitly elevate, run distribution operation, report outcome.
- Output: Protected installation/service/adapter setup or scoped uninstall.

## 5. Typical AI Task Patterns
Preserve the runtime boundaries in ARCHITECTURE.md. Update module context and data flow with structural changes; run applicable behavior tests and workspace checks. Report unverified external integration honestly.

Run `cargo check -p rl-setup --locked` to verify this entry point builds. Use the [local verification procedure](../../docs/BUILDING.md#local-verification) for its dependencies.

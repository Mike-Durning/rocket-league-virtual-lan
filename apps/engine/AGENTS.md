# AGENTS.md: engine

## 1. Identity & Context
Follow the [parent guidance](../AGENTS.md). Role: Unprivileged session orchestration. Scope: this domain's contracts and effects only.

## 2. Invariants & Constraints
No UI or game hooks. Packet forwarding has independent tasks; transfers and disk work must not block the GUI. Publisher trust is independent of community configuration. Performance is mandatory. Use tracing; expose library APIs through lib.rs; keep intent-scoped source files normally below 200 lines.

## 3. Component Architecture
`src/` owns production behavior; source-level AGENTS.md lists components. Contract/recovery/network tests stay with their owner or in tests/.

## 4. Data Flow (Inbound/Outbound)
- Input: Versioned requests from authenticated profile clients, peer events, community responses and local Stats API.
- Processing: Validate -> verify/cache -> prepare via broker -> guide play -> observe -> restore; coalesce snapshots.
- Output: Versioned UI snapshots, peer commands, narrow broker requests and redacted diagnostics.

## 5. Typical AI Task Patterns
Preserve the runtime boundaries in ARCHITECTURE.md. Update module context and data flow with structural changes; run applicable behavior tests and workspace checks. Report unverified external integration honestly.

Use the [executable contract procedures](../../docs/BUILDING.md#checkout-local-dev-and-browser-review) to verify the command and the engine result on a fixture profile.

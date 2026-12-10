# AGENTS.md: protocol

## 1. Identity & Context
Follow the [parent guidance](../AGENTS.md). Role: Versioned serialization and validation contracts. Scope: this domain's contracts and effects only.

## 2. Invariants & Constraints
No OS effects. Validate before allocation or use; keep peer, broker and publisher trust separate. Performance is mandatory. Use tracing; expose library APIs through lib.rs; keep intent-scoped source files normally below 200 lines.

## 3. Component Architecture
`src/` owns production behavior; source-level AGENTS.md lists components. Contract/recovery/network tests stay with their owner or in tests/.

## 4. Data Flow (Inbound/Outbound)
- Input: GUI commands, peer data, community DTOs and publisher metadata.
- Processing: Validate versions, identities, paths, sizes and bounded frames.
- Output: Typed messages/manifests and actionable validation errors.

## 5. Typical AI Task Patterns
Preserve the runtime boundaries in ARCHITECTURE.md. Update module context and data flow with structural changes; run applicable behavior tests and workspace checks. Report unverified external integration honestly.

Run `cargo test -p rl-protocol --locked`. The package and its integration tests should pass.

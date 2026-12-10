# AGENTS.md: server

## 1. Identity & Context
Follow the [parent guidance](../AGENTS.md). Role: Community service composition root. Scope: this domain's contracts and effects only.

## 2. Invariants & Constraints
Run without desktop/game dependencies. Public TLS and operator-owned persistence are explicit inputs. Performance is mandatory. Use tracing; expose library APIs through lib.rs; keep intent-scoped source files normally below 200 lines.

## 3. Component Architecture
`src/` owns production behavior; source-level AGENTS.md lists components. Contract/recovery/network tests stay with their owner or in tests/.

## 4. Data Flow (Inbound/Outbound)
- Input: CLI configuration path and OS shutdown signal.
- Processing: Initialize tracing/TLS and compose the community library.
- Output: Directory and optional explicitly configured relay listeners.

## 5. Typical AI Task Patterns
Preserve the runtime boundaries in ARCHITECTURE.md. Update module context and data flow with structural changes; run applicable behavior tests and workspace checks. Report unverified external integration honestly.

Run `cargo check -p rl-server --locked` to verify this entry point builds. Use the [local verification procedure](../../docs/BUILDING.md#local-verification) for its dependencies.

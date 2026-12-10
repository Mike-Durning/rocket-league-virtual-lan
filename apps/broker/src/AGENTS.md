# AGENTS.md: apps/broker/src

## 1. Identity & Context
Inherits [broker parent instructions](../AGENTS.md) and the grand strategy in root ARCHITECTURE.md. Role: Windows service composition and worker entry. Scope: the components listed below; delegate neighboring responsibilities to their owning domain.

## 2. Invariants & Constraints
No gameplay packet processing in the service. Validate protected configuration and installed caller roles. Use tracing. No blocking I/O in GUI or packet hot paths. Keep files grouped by intent, normally below 200 lines. Public library APIs are re-exported only through lib.rs.

## 3. Component Architecture
| File/Path | Responsibility | Key Pattern |
|---|---|---|
| `main.rs` | Parse entry arguments and compose domain services | Typed boundary / explicit ownership |

## 4. Data Flow (Inbound/Outbound)
- Input: SCM service events or supervisor worker arguments.
- Processing: Initialize service tracing, supervise versioned worker, dispatch narrow broker protocol. The table identifies which component owns each step.
- Output: Privileged broker listener and clean stop/recovery. Route effects back through the documented domain boundary; do not invert ownership.

## 5. Typical AI Task Patterns
When adding/refactoring components, update this table and runtime data flow in the same change. Preserve version/trust/recovery contracts and update behavioral tests when public behavior changes. Run cargo fmt, strict Clippy, relevant tests and xtask check. See MODULE-MODULARIZATION.md for justified size exceptions; do not compress unrelated responsibilities to meet the count.

Run `cargo check -p rl-broker --locked` to verify this entry point builds. Use the [local verification procedure](../../../docs/BUILDING.md#local-verification) for its dependencies.

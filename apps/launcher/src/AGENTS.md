# AGENTS.md: apps/launcher/src

## 1. Identity & Context
Inherits [launcher parent instructions](../AGENTS.md) and the grand strategy in root ARCHITECTURE.md. Role: Independent stable bootstrap and versioned update supervisor. Scope: the components listed below; delegate neighboring responsibilities to their owning domain.

## 2. Invariants & Constraints
Preserve recovery when a versioned desktop/launcher/broker fails. A forwarded second instance must not trigger rollback. Use tracing. No blocking I/O in GUI or packet hot paths. Keep files grouped by intent, normally below 200 lines. Public library APIs are re-exported only through lib.rs.

## 3. Component Architecture
| File/Path | Responsibility | Key Pattern |
|---|---|---|
| `main.rs` | Parse entry arguments and compose domain services | Typed boundary / explicit ownership |

## 4. Data Flow (Inbound/Outbound)
- Input: OS launch/deep link, protected activation state, optional publisher feed or explicit Network Setup request.
- Processing: Run the selected version, monitor health, fetch signed changes when idle, request broker activation/rollback. The table identifies which component owns each step.
- Output: Healthy desktop or recoverable failure; no direct privileged replacement. Route effects back through the documented domain boundary; do not invert ownership.

## 5. Typical AI Task Patterns
When adding/refactoring components, update this table and runtime data flow in the same change. Preserve version/trust/recovery contracts and update behavioral tests when public behavior changes. Run cargo fmt, strict Clippy, relevant tests and xtask check. See MODULE-MODULARIZATION.md for justified size exceptions; do not compress unrelated responsibilities to meet the count.

Run `cargo check -p rl-launcher --locked` to verify this entry point builds. Use the [local verification procedure](../../../docs/BUILDING.md#local-verification) for its dependencies.

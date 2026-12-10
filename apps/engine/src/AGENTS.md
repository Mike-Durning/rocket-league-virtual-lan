# AGENTS.md: apps/engine/src

## 1. Identity & Context
Inherits [engine parent instructions](../AGENTS.md) and the grand strategy in root ARCHITECTURE.md. Role: Unprivileged session orchestration. Scope: the components listed below; delegate neighboring responsibilities to their owning domain.

## 2. Invariants & Constraints
No UI or game hooks. Packet forwarding has independent tasks; transfers and disk work must not block the GUI. Publisher trust is independent of community configuration. Use tracing. No blocking I/O in GUI or packet hot paths. Keep files grouped by intent, normally below 200 lines. Public library APIs are re-exported only through lib.rs.

## 3. Component Architecture
| File/Path | Responsibility | Key Pattern |
|---|---|---|
| `main.rs` | Resolve the selected profile, elect its writer and serve the control API | Recheck protected activation under the writer lock before opening profile state |

## 4. Data Flow (Inbound/Outbound)
- Input: Versioned requests from authenticated profile clients, peer events, community responses and local Stats API.
- Processing: Validate -> verify/cache -> prepare via broker -> guide play -> observe -> restore; coalesce snapshots. The table identifies which component owns each step.
- Output: Versioned UI snapshots, peer commands, narrow broker requests and redacted diagnostics. Route effects back through the documented domain boundary; do not invert ownership.

## 5. Typical AI Task Patterns
When adding/refactoring components, update this table and runtime data flow in the same change. Preserve version/trust/recovery contracts and update behavioral tests when public behavior changes. Run cargo fmt, strict Clippy, relevant tests and xtask check. See MODULE-MODULARIZATION.md for justified size exceptions; do not compress unrelated responsibilities to meet the count.

Use the [executable contract procedures](../../../docs/BUILDING.md#checkout-local-dev-and-browser-review) to verify the command and the engine result on a fixture profile.

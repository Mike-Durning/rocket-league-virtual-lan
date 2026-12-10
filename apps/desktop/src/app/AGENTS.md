# AGENTS.md: apps/desktop/src/app

## 1. Identity & Context
Inherits [desktop parent instructions](../AGENTS.md) and the grand strategy in root ARCHITECTURE.md. Role: egui presentation and user interaction. Scope: the components listed below; delegate neighboring responsibilities to their owning domain.

## 2. Invariants & Constraints
No hashing, disk/network transfer or decoding on the UI thread. Separate network/map/match readiness. Do not expose deferred game automation controls. Use tracing. No blocking I/O in GUI or packet hot paths. Keep files grouped by intent, normally below 200 lines. Public library APIs are re-exported only through lib.rs.

## 3. Component Architecture
| File/Path | Responsibility | Key Pattern |
|---|---|---|
| `render.rs` | Compose navigation, status and content panels and repaint from events | The sidebar offers Start when the connection has confirmed a stopped profile. |
| `tests/` | Tests subdomain; inherits these constraints and refines components locally | Typed boundary / explicit ownership |
| `tests.rs` | Behavior fixtures and failure/recovery assertions | Typed boundary / explicit ownership |

## 4. Data Flow (Inbound/Outbound)
- Input: Coalesced engine snapshots, keyboard/pointer/drop events and tray/deep links.
- Processing: Render intent-scoped pages and map previews; enqueue typed commands; repaint on changes. The table identifies which component owns each step.
- Output: AppCommand values, window/tray effects and a startup health signal. Route effects back through the documented domain boundary; do not invert ownership.

## 5. Typical AI Task Patterns
When adding/refactoring components, update this table and runtime data flow in the same change. Preserve version/trust/recovery contracts and update behavioral tests when public behavior changes. Run cargo fmt, strict Clippy, relevant tests and xtask check. See MODULE-MODULARIZATION.md for justified size exceptions; do not compress unrelated responsibilities to meet the count.

Run `cargo test -p rl-desktop --lib --locked` for the shared UI. Use the [native and paired browser procedures](../../../../docs/BUILDING.md#checkout-local-dev-and-browser-review) for platform behavior.

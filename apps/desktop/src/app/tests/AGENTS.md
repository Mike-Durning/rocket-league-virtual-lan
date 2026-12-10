# AGENTS.md: apps/desktop/src/app/tests

## 1. Identity & Context
Inherits [desktop parent instructions](../AGENTS.md) and the grand strategy in root ARCHITECTURE.md. Role: egui presentation and user interaction. Scope: the components listed below; delegate neighboring responsibilities to their owning domain.

## 2. Invariants & Constraints
No hashing, disk/network transfer or decoding on the UI thread. Separate network/map/match readiness. Do not expose deferred game automation controls. Use tracing. No blocking I/O in GUI or packet hot paths. Keep files grouped by intent, normally below 200 lines. Public library APIs are re-exported only through lib.rs.

## 3. Component Architecture
| File/Path | Responsibility | Key Pattern |
|---|---|---|
| `annotation_targets.rs` | Verify annotation IDs at the painted text of each page heading and operation editor controls | Opens the panel with pointer input and checks the same picker results serialized for the browser |
| `lifecycle.rs` | Observe tray-open activation without a render pass | Native egui viewport commands |
| `offline_preferences.rs` | Exercise local save and reload with unavailable, corrupt and invalid settings | In-memory eframe storage, no engine |
| `review_replies.rs` | Check the draft ID and revision that remain on the painted review panel as replies arrive | Exercises out-of-order replies and can replay a paired engine transcript |
| `destination_review.rs` | Exercise the review buttons after another client publishes the same map | Replay the stale and refreshed previews returned by the engine |
| `job_history.rs` | Page, inspect and acknowledge an older job through the shared activity controls | Uses the paired API pages when `RLLAN_TEST_HISTORY_REPORT` is set |

## 4. Data Flow (Inbound/Outbound)
- Input: Coalesced engine snapshots, keyboard/pointer/drop events and tray/deep links.
- Processing: Render intent-scoped pages and map previews; enqueue typed commands; repaint on changes. The table identifies which component owns each step.
- Output: AppCommand values, window/tray effects and a startup health signal. Route effects back through the documented domain boundary; do not invert ownership.

## 5. Typical AI Task Patterns
When adding/refactoring components, update this table and runtime data flow in the same change. Preserve version/trust/recovery contracts and update behavioral tests when public behavior changes. Run cargo fmt, strict Clippy, relevant tests and xtask check. See MODULE-MODULARIZATION.md for justified size exceptions; do not compress unrelated responsibilities to meet the count.

Run `cargo test -p rl-desktop --lib --locked` for the shared UI. Use the [native and paired browser procedures](../../../../../docs/BUILDING.md#checkout-local-dev-and-browser-review) for platform behavior.

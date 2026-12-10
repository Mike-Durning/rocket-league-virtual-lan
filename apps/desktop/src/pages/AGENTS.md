# AGENTS.md: apps/desktop/src/pages

## 1. Identity & Context
Inherits [desktop parent instructions](../AGENTS.md) and the grand strategy in root ARCHITECTURE.md. Role: egui presentation and user interaction. Scope: the components listed below; delegate neighboring responsibilities to their owning domain.

## 2. Invariants & Constraints
No hashing, disk/network transfer or decoding on the UI thread. Separate network/map/match readiness. Do not expose deferred game automation controls. Use tracing. No blocking I/O in GUI or packet hot paths. Keep files grouped by intent, normally below 200 lines. Public library APIs are re-exported only through lib.rs.

## 3. Component Architecture
| File/Path | Responsibility | Key Pattern |
|---|---|---|
| `friends.rs` | Present community-scoped app friend requests and optional Discord link | Typed boundary / explicit ownership |
| `activity.rs`, `activity/` | Inspect jobs and draft revisions, handle conflicts, and invoke catalog operations | The engine owns all results and revision checks |
| `import_form.rs` | Submit a path to stage on the engine's PC | File dropping is a native window action |
| `maps.rs` | Browse/search/import/source/favorite/recent/remove cached map views | Typed boundary / explicit ownership |
| `mod.rs` | Intent-scoped mod behavior; see its local contracts | Typed boundary / explicit ownership |
| `play.rs` | Guide native LAN hosting/joining and show distinct readiness/metrics | Typed boundary / explicit ownership |
| `room_forms.rs` | Present create and join controls side by side or stacked according to available width | Both layouts emit the same commands |
| `room_members.rs` | Show member readiness and host moderation controls | Target IDs use room and member identity across roster changes |
| `engine_options.rs` | Edit engine lifecycle and notification preferences | Typed, revision-guarded settings |
| `rooms.rs` | Public directory room validation/listing/membership selection | Typed boundary / explicit ownership |
| `settings.rs` | Present install correction, setup/repair and diagnostic controls | Typed boundary / explicit ownership |
| `settings_updates.rs` | Explain manual MSI and online update choices based on publisher configuration | The protected launcher and broker own activation |

## 4. Data Flow (Inbound/Outbound)
Settings and review pages use the shared disclosure control so assistive input can expand and collapse each section.

- Input: Coalesced engine snapshots, keyboard/pointer/drop events and tray/deep links.
- Processing: Render intent-scoped pages and map previews; enqueue typed commands; repaint on changes. The table identifies which component owns each step.
- Output: AppCommand values, window/tray effects and a startup health signal. Route effects back through the documented domain boundary; do not invert ownership.

Each main heading has its own annotation target. The operation editor exposes its disclosure, selected operation, schema, arguments field and Run button separately. Keep input values out of annotation names.

## 5. Typical AI Task Patterns
When adding/refactoring components, update this table and runtime data flow in the same change. Preserve version/trust/recovery contracts and update behavioral tests when public behavior changes. Run cargo fmt, strict Clippy, relevant tests and xtask check. See MODULE-MODULARIZATION.md for justified size exceptions; do not compress unrelated responsibilities to meet the count.

Run `cargo test -p rl-desktop --lib --locked` for the shared UI. Use the [native and paired browser procedures](../../../../docs/BUILDING.md#checkout-local-dev-and-browser-review) for platform behavior.

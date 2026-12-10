# AGENTS.md: apps/desktop/src

## 1. Identity & Context
Inherits [desktop parent instructions](../AGENTS.md) and the grand strategy in root ARCHITECTURE.md. Role: egui presentation and user interaction. Scope: the components listed below; delegate neighboring responsibilities to their owning domain.

## 2. Invariants & Constraints
No hashing, disk/network transfer or decoding on the UI thread. Separate network/map/match readiness. Do not expose deferred game automation controls. Use tracing. No blocking I/O in GUI or packet hot paths. Keep files grouped by intent, normally below 200 lines. Public library APIs are re-exported only through lib.rs.

## 3. Component Architecture
| File/Path | Responsibility | Key Pattern |
|---|---|---|
| `app/` | App subdomain; inherits these constraints and refines components locally | Typed boundary / explicit ownership |
| `app.rs` | Hold presentation state and typed command/snapshot envelopes | Typed boundary / explicit ownership |
| `connection.rs` | Own the bounded reply inbox, latest view and confirmed stopped state for each UI | Native and browser adapters distinguish waiting for updates from a stopped profile. The sidebar uses that state to offer Start. |
| `native_connection.rs`, `web.rs` | Adapt native IPC and the browser host to the same command and snapshot contracts | Shared Rust presentation |
| `appearance.rs`, `geometry.rs` | Restore local preferences before connecting and save eligible native placement | Windows chooses the monitor with the largest intersection with the saved window bounds. The desktop stores the measured outer size in pixels locally. Profile placement keeps its physical origin and client dimensions in points. |
| `disclosure.rs` | Connect accessibility expand and collapse actions to the egui section state | Use the same section for pointer, keyboard and assistive input. |
| `picking.rs`, `picking/` | Track clipped widget bounds, paint order and record-based target IDs | Pick the topmost layer, then the most specific target |
| `shell.rs`, `shell/`, `window.rs` | Own tray activation, graphics-child lifetime and connected-frame readiness | Separate the resident shell from the renderer |
| `main.rs` | Parse entry arguments and compose domain services | Typed boundary / explicit ownership |
| `pages/` | Pages subdomain; inherits these constraints and refines components locally | Typed boundary / explicit ownership |
| `preview.rs` | Download/decode bounded thumbnails off the UI thread and bound texture caching | Typed boundary / explicit ownership |
| `tray.rs`, `tray_badge.rs` | Translate tray actions into lifecycle events and display the engine's filtered unread count | Update the Windows icon and tooltip when their values change. Keep notification filtering in the engine. |

## 4. Data Flow (Inbound/Outbound)
- Input: Coalesced engine snapshots, keyboard/pointer/drop events and tray/deep links.
- Processing: Render intent-scoped pages and map previews; enqueue typed commands; repaint on changes. The table identifies which component owns each step.
- Output: AppCommand values, window/tray effects and a startup health signal. Route effects back through the documented domain boundary; do not invert ownership.

## 5. Typical AI Task Patterns
When adding/refactoring components, update this table and runtime data flow in the same change. Preserve version/trust/recovery contracts and update behavioral tests when public behavior changes. Run cargo fmt, strict Clippy, relevant tests and xtask check. See MODULE-MODULARIZATION.md for justified size exceptions; do not compress unrelated responsibilities to meet the count.

Run `cargo test -p rl-desktop --lib --locked` for the shared UI. Use the [native and paired browser procedures](../../../docs/BUILDING.md#checkout-local-dev-and-browser-review) for platform behavior.

The ordinary web build exposes control picking for Codex annotations. The `review-tools` Cargo feature also compiles sample libraries, repaint requests and frame timings for the developer preview.

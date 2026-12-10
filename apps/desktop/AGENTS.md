# AGENTS.md: desktop

## 1. Identity & Context
Follow the [parent guidance](../AGENTS.md). Role: egui presentation and user interaction. Scope: this domain's contracts and effects only.

## 2. Invariants & Constraints
No hashing, disk/network transfer or decoding on the UI thread. Separate network/map/match readiness. Do not expose deferred game automation controls. Performance is mandatory. Use tracing; expose library APIs through lib.rs; keep intent-scoped source files normally below 200 lines.

## 3. Component Architecture
`src/` owns production behavior; source-level AGENTS.md lists components. Contract/recovery/network tests stay with their owner or in tests/.

## 4. Data Flow (Inbound/Outbound)
- Input: Coalesced engine snapshots, keyboard/pointer/drop events and tray/deep links.
- Processing: Render intent-scoped pages and map previews; enqueue typed commands; repaint on changes.
- Output: AppCommand values, window/tray effects, invitations copied to the native Windows clipboard and a startup health signal. Keep eframe's clipboard feature enabled for the Windows desktop.

## 5. Typical AI Task Patterns
Preserve the runtime boundaries in ARCHITECTURE.md. Update module context and data flow with structural changes; run applicable behavior tests and workspace checks. Report unverified external integration honestly.

Run `cargo test -p rl-desktop --lib --locked` for the shared UI. Use the [native and paired browser procedures](../../docs/BUILDING.md#checkout-local-dev-and-browser-review) for platform behavior.

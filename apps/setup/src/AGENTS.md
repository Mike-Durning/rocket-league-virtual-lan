# AGENTS.md: apps/setup/src

## 1. Identity & Context
Inherits [setup parent instructions](../AGENTS.md) and the grand strategy in root ARCHITECTURE.md. Role: Explicit installation/repair/uninstall UI. Scope: the components listed below; delegate neighboring responsibilities to their owning domain.

## 2. Invariants & Constraints
Builds/tests never install. Preserve user map data and recovery conflicts. Only the original explicit setup action elevates. Use tracing. No blocking I/O in GUI or packet hot paths. Keep files grouped by intent, normally below 200 lines. Public library APIs are re-exported only through lib.rs.

## 3. Component Architecture
| File/Path | Responsibility | Key Pattern |
|---|---|---|
| `main.rs` | Parse entry arguments and compose domain services | Typed boundary / explicit ownership |
| `native.rs` | Start the UI and own explicit elevation for installation, repair and removal | Run effects off the UI thread |
| `installed_update.rs` | Resolve default MSI inputs for protected setup and invoke the protected launcher for manual updates | Report launcher status without elevation |

## 4. Data Flow (Inbound/Outbound)
- Input: User-selected payload/driver path and original user SID/data directory.
- Processing: Present setup, explicitly elevate, run distribution operation, report outcome. The table identifies which component owns each step.
- Output: Protected installation/service/adapter setup or scoped uninstall. Route effects back through the documented domain boundary; do not invert ownership.

## 5. Typical AI Task Patterns
When adding/refactoring components, update this table and runtime data flow in the same change. Preserve version/trust/recovery contracts and update behavioral tests when public behavior changes. Run cargo fmt, strict Clippy, relevant tests and xtask check. See MODULE-MODULARIZATION.md for justified size exceptions; do not compress unrelated responsibilities to meet the count.

Run `cargo check -p rl-setup --locked` to verify this entry point builds. Use the [local verification procedure](../../../docs/BUILDING.md#local-verification) for its dependencies.

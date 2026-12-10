# AGENTS.md: apps/server/src

## 1. Identity & Context
Inherits [server parent instructions](../AGENTS.md) and the grand strategy in root ARCHITECTURE.md. Role: Community service composition root. Scope: the components listed below; delegate neighboring responsibilities to their owning domain.

## 2. Invariants & Constraints
Run without desktop/game dependencies. Public TLS and operator-owned persistence are explicit inputs. Use tracing. No blocking I/O in GUI or packet hot paths. Keep files grouped by intent, normally below 200 lines. Public library APIs are re-exported only through lib.rs.

## 3. Component Architecture
| File/Path | Responsibility | Key Pattern |
|---|---|---|
| `main.rs` | Parse entry arguments and compose domain services | Typed boundary / explicit ownership |

## 4. Data Flow (Inbound/Outbound)
- Input: CLI configuration path and OS shutdown signal.
- Processing: Initialize tracing/TLS and compose the community library. The table identifies which component owns each step.
- Output: Directory and optional explicitly configured relay listeners. Route effects back through the documented domain boundary; do not invert ownership.

## 5. Typical AI Task Patterns
When adding/refactoring components, update this table and runtime data flow in the same change. Preserve version/trust/recovery contracts and update behavioral tests when public behavior changes. Run cargo fmt, strict Clippy, relevant tests and xtask check. See MODULE-MODULARIZATION.md for justified size exceptions; do not compress unrelated responsibilities to meet the count.

Run `cargo check -p rl-server --locked` to verify this entry point builds. Use the [local verification procedure](../../../docs/BUILDING.md#local-verification) for its dependencies.

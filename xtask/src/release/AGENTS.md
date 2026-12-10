# AGENTS.md: xtask/src/release

## 1. Identity & Context
Inherits [xtask parent instructions](../AGENTS.md) and the grand strategy in root ARCHITECTURE.md. Role: Build hygiene, dependency inventory, benchmark and offline release packaging. Scope: the components listed below; delegate neighboring responsibilities to their owning domain.

## 2. Invariants & Constraints
Never install drivers, change game files or publish. Do not treat evidence file presence or synthetic timing as real acceptance evidence. Use tracing. No blocking I/O in GUI or packet hot paths. Keep files grouped by intent, normally below 200 lines. Public library APIs are re-exported only through lib.rs.

## 3. Component Architecture
| File/Path | Responsibility | Key Pattern |
|---|---|---|
| `driver_package.rs` | Intent-scoped driver package behavior; see its local contracts | Typed boundary / explicit ownership |
| `options.rs` | Resolve packaging inputs and distinct qualification and production outputs | Evidence gates apply to production |

## 4. Data Flow (Inbound/Outbound)
- Input: Explicit developer command and recorded release inputs.
- Processing: Check module docs/size; collect licenses/checksums; microbenchmark; validate/sign qualified payloads. The table identifies which component owns each step.
- Output: Check results, inventory, unqualified candidate or signed offline release folder. Route effects back through the documented domain boundary; do not invert ownership.

## 5. Typical AI Task Patterns
When adding/refactoring components, update this table and runtime data flow in the same change. Preserve version/trust/recovery contracts and update behavioral tests when public behavior changes. Run cargo fmt, strict Clippy, relevant tests and xtask check. See MODULE-MODULARIZATION.md for justified size exceptions; do not compress unrelated responsibilities to meet the count.

Run `cargo run -p xtask --locked -- check`. Follow the [build and package procedures](../../../docs/BUILDING.md) for changes to artifact paths or packaging.

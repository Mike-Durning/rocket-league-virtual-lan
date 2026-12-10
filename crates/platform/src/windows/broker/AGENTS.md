# AGENTS.md: crates/platform/src/windows/broker

## 1. Identity & Context
Inherits [platform parent instructions](../AGENTS.md) and the grand strategy in root ARCHITECTURE.md. Role: Windows effects and privileged broker boundary. Scope: the components listed below; delegate neighboring responsibilities to their owning domain.

## 2. Invariants & Constraints
Confine unsafe code to documented Windows FFI. Authenticate both IPC ends. Never accept arbitrary shell commands or protected write targets. Use tracing. No blocking I/O in GUI or packet hot paths. Keep files grouped by intent, normally below 200 lines. Public library APIs are re-exported only through lib.rs.

## 3. Component Architecture
| File/Path | Responsibility | Key Pattern |
|---|---|---|
| `adapter_control.rs` | Set owned TAP media status and derive room subnet addressing | Typed boundary / explicit ownership |
| `adapter_lease.rs` | Open only the owned TAP device and transfer its handle to the authenticated engine | Typed boundary / explicit ownership |
| `listener.rs` | Create the protected local pipe and monitor engine lease/process lifetime | Typed boundary / explicit ownership |
| `local_authentication.rs` | Validate installed client image/role and bound IPC framing | Typed boundary / explicit ownership |
| `network_recovery.rs` | Persist/recover the exact app-assigned adapter address lease | Typed boundary / explicit ownership |

## 4. Data Flow (Inbound/Outbound)
- Input: Validated installs, typed broker requests, explicit setup actions and local observations.
- Processing: Discover/launch, authenticate local components, journal effects, configure only the owned adapter/rule, stage signed updates. The table identifies which component owns each step.
- Output: Typed broker replies, transferred TAP handles, local observations and recovery outcomes. Route effects back through the documented domain boundary; do not invert ownership.

## 5. Typical AI Task Patterns
When adding/refactoring components, update this table and runtime data flow in the same change. Preserve version/trust/recovery contracts and update behavioral tests when public behavior changes. Run cargo fmt, strict Clippy, relevant tests and xtask check. See MODULE-MODULARIZATION.md for justified size exceptions; do not compress unrelated responsibilities to meet the count.

Run `cargo test -p rl-platform --locked`. The package and its integration tests should pass.

# AGENTS.md: crates/platform/src

## 1. Identity & Context
Inherits [platform parent instructions](../AGENTS.md) and the grand strategy in root ARCHITECTURE.md. Role: Windows effects and privileged broker boundary. Scope: the components listed below; delegate neighboring responsibilities to their owning domain.

## 2. Invariants & Constraints
Confine unsafe code to documented Windows FFI. Authenticate both IPC ends. Never accept arbitrary shell commands or protected write targets. Use tracing. No blocking I/O in GUI or packet hot paths. Keep files grouped by intent, normally below 200 lines. Public library APIs are re-exported only through lib.rs.

## 3. Component Architecture
| File/Path | Responsibility | Key Pattern |
|---|---|---|
| `broker_contract.rs` | Allowlist versioned privileged requests and responses | Typed boundary / explicit ownership |
| `discovery.rs` | Detect Steam libraries/Epic manifests and validate corrected game paths | Typed boundary / explicit ownership |
| `engine_client.rs` | Distinguish passive attachment from explicit start, verify API replies and subscribe to views | Shared by native, CLI and loopback adapters |
| `engine_profile.rs` | Resolve the selected engine, canonical profile key, endpoint and exclusive writer lock | One writer per profile |
| `lib.rs` | Re-export the domain public API; keep implementation modules private | Typed boundary / explicit ownership |
| `logging.rs` | Bound engine log file growth with a two-file rotation ring | Typed boundary / explicit ownership |
| `observation.rs` | Read bounded local game logs/process state without changing game configuration | Typed boundary / explicit ownership |
| `paths.rs` | Resolve per-user data, machine state and protected installation locations | Typed boundary / explicit ownership |
| `private_file.rs` | Write private checkout-local pairing and launch descriptors | Restrict access before exposing their contents |
| `secrets.rs` | Load/persist the local identity using DPAPI on Windows | Typed boundary / explicit ownership |
| `windows/` | Windows subdomain; inherits these constraints and refines components locally | Typed boundary / explicit ownership |

## 4. Data Flow (Inbound/Outbound)
- Input: Validated installs, typed broker requests, explicit setup actions and local observations.
- Processing: Discover/launch, authenticate local components, journal effects, configure only the owned adapter/rule, stage signed updates. The table identifies which component owns each step.
- Output: Typed broker replies, transferred TAP handles, local observations and recovery outcomes. Route effects back through the documented domain boundary; do not invert ownership.

## 5. Typical AI Task Patterns
When adding/refactoring components, update this table and runtime data flow in the same change. Preserve version/trust/recovery contracts and update behavioral tests when public behavior changes. Run cargo fmt, strict Clippy, relevant tests and xtask check. See MODULE-MODULARIZATION.md for justified size exceptions; do not compress unrelated responsibilities to meet the count.

Run `cargo test -p rl-platform --locked`. The package and its integration tests should pass.

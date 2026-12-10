# AGENTS.md: crates/platform/src/windows

## 1. Identity & Context
Inherits [platform parent instructions](../AGENTS.md) and the grand strategy in root ARCHITECTURE.md. Role: Windows effects and privileged broker boundary. Scope: the components listed below; delegate neighboring responsibilities to their owning domain.

## 2. Invariants & Constraints
Confine unsafe code to documented Windows FFI. Authenticate both IPC ends. Never accept arbitrary shell commands or protected write targets. Use tracing. No blocking I/O in GUI or packet hot paths. Keep files grouped by intent, normally below 200 lines. Public library APIs are re-exported only through lib.rs.

## 3. Component Architecture
| File/Path | Responsibility | Key Pattern |
|---|---|---|
| `broker/` | Broker subdomain; inherits these constraints and refines components locally | Typed boundary / explicit ownership |
| `broker.rs` | Authorize typed operations and coordinate adapter/map/update recovery | Typed boundary / explicit ownership |
| `broker_client.rs` | Authenticate the broker image and issue bounded typed IPC requests | Typed boundary / explicit ownership |
| `driver.rs` | Discover/install the app-owned signed TAP adapter through SetupAPI | Typed boundary / explicit ownership |
| `engine_launch.rs` | Start the standalone engine and observe early exit without binding its lifetime to the requesting client | Explicit start |
| `engine_pipe.rs` | Authenticate local engine IPC peers and recognize the native graphics client for placement writes | Per-user, per-profile endpoint |
| `firewall.rs` | Manage the app-owned game executable/subnet UDP rule | Typed boundary / explicit ownership |
| `integration.rs` | Register app URL/uninstall integration and explicit setup elevation | Typed boundary / explicit ownership |
| `ip.rs` | Assign/remove exact virtual addresses through IP Helper | Typed boundary / explicit ownership |
| `mod.rs` | Intent-scoped mod behavior; see its local contracts | Typed boundary / explicit ownership |
| `native.rs` | Declare reviewed Windows ABI functions and owned buffer/handle layouts | Typed boundary / explicit ownership |
| `process.rs` | Launch through verified launcher URIs and observe game process lifetime | Typed boundary / explicit ownership |
| `registry.rs` | Read bounded launcher/adapter registry values | Typed boundary / explicit ownership |
| `user_installation.rs` | Verify the current user's registered MSI directory and recognize direct protected version directories | Checkout-local executables keep their selected sibling engine |
| `route_conflicts.rs` | Reject virtual-subnet overlap with existing non-default routes | Typed boundary / explicit ownership |
| `security.rs` | Apply protected ACLs and DPAPI/system-random identity operations | Typed boundary / explicit ownership |
| `service/` | Service subdomain; inherits these constraints and refines components locally | Typed boundary / explicit ownership |
| `service.rs` | Install/stop SCM service and supervise versioned broker workers | Typed boundary / explicit ownership |
| `shortcut.rs` | Intent-scoped shortcut behavior; see its local contracts | Typed boundary / explicit ownership |
| `signature.rs` | Verify Authenticode through Windows trust APIs | Typed boundary / explicit ownership |
| `single_instance.rs` | Forward bounded per-profile desktop signals and check that the shell is present | Verify the receiving executable and wait for idle shutdown when switching a protected version |
| `tap.rs` | Own overlapped IOCP I/O, bounded frame queues and safe cancellation drainage | Typed boundary / explicit ownership |
| `uninstall.rs` | Remove only the configured adapter and schedule owned in-use file deletion | Typed boundary / explicit ownership |
| `update_install/` | Update install subdomain; inherits these constraints and refines components locally | Typed boundary / explicit ownership |
| `update_install.rs` | Verify/copy publisher components to protected versions and activate/rollback | Typed boundary / explicit ownership |

## 4. Data Flow (Inbound/Outbound)
- Input: Validated installs, typed broker requests, explicit setup actions and local observations.
- Processing: Discover/launch, authenticate local components, journal effects, configure only the owned adapter/rule, stage signed updates. The table identifies which component owns each step.
- Output: Typed broker replies, transferred TAP handles, local observations and recovery outcomes. Route effects back through the documented domain boundary; do not invert ownership.

## 5. Typical AI Task Patterns
When adding/refactoring components, update this table and runtime data flow in the same change. Preserve version/trust/recovery contracts and update behavioral tests when public behavior changes. Run cargo fmt, strict Clippy, relevant tests and xtask check. See MODULE-MODULARIZATION.md for justified size exceptions; do not compress unrelated responsibilities to meet the count.

Run `cargo test -p rl-platform --locked`. The package and its integration tests should pass.

# AGENTS.md: crates/distribution/src

## 1. Identity & Context
Inherits [distribution parent instructions](../AGENTS.md) and the grand strategy in root ARCHITECTURE.md. Role: Installer, signed updates and independent launch recovery. Scope: the components listed below; delegate neighboring responsibilities to their owning domain.

## 2. Invariants & Constraints
Community servers cannot authorize binaries. Never update during a room/game transaction. Retain previous healthy release and anti-replay sequence. Use tracing. No blocking I/O in GUI or packet hot paths. Keep files grouped by intent, normally below 200 lines. Public library APIs are re-exported only through lib.rs.

## 3. Component Architecture
| File/Path | Responsibility | Key Pattern |
|---|---|---|
| `installation.rs` | Compose explicit setup/repair and guarded uninstall effects | Typed boundary / explicit ownership |
| `installation_payload.rs` | Verify all staged installer components before replacing an installed version | Typed boundary / explicit ownership |
| `launcher.rs` | Resolve protected activation and bootstrap the recoverable versioned launcher | Typed boundary / explicit ownership |
| `lib.rs` | Re-export the domain public API; keep implementation modules private | Typed boundary / explicit ownership |
| `managed.rs` | Supervise desktop health and defer/pause background updates for gameplay | Typed boundary / explicit ownership |
| `manual.rs` | Stage the current user's registered MSI beside the update cache, then apply it through the broker | Reuse the profile lock and managed startup recovery |
| `repair_service.rs` | Intent-scoped repair service behavior; see its local contracts | Typed boundary / explicit ownership |
| `staging.rs` | Fetch bounded signed metadata and cache/reuse verified changed components | Typed boundary / explicit ownership |
| `switch.rs` | Reserve the profile writer during version activation or health rollback | Busy engines retain ownership. A delayed old health report cannot roll back a newer version. |
| `uninstall_files.rs` | Restrict cleanup to the owned installation tree and preserve user data | Typed boundary / explicit ownership |

## 4. Data Flow (Inbound/Outbound)
- Input: Explicit setup payloads or publisher-signed metadata and components.
- Processing: Validate trust/expiry/sequence -> bounded stage/hash -> defer for game/transactions -> atomic activate -> health/rollback. The table identifies which component owns each step.
- Output: Side-by-side protected versions, activation journal and supervised desktop process. Route effects back through the documented domain boundary; do not invert ownership.

## 5. Typical AI Task Patterns
When adding/refactoring components, update this table and runtime data flow in the same change. Preserve version/trust/recovery contracts and update behavioral tests when public behavior changes. Run cargo fmt, strict Clippy, relevant tests and xtask check. See MODULE-MODULARIZATION.md for justified size exceptions; do not compress unrelated responsibilities to meet the count.

Run `cargo test -p rl-distribution --locked`. The package and its integration tests should pass.

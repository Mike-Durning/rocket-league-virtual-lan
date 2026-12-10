# AGENTS.md: crates/engine/src

## 1. Identity & Context
Inherits [engine parent instructions](../AGENTS.md) and the grand strategy in root ARCHITECTURE.md. Role: Unprivileged session orchestration. Scope: the components listed below; delegate neighboring responsibilities to their owning domain.

## 2. Invariants & Constraints
No UI or game hooks. Packet forwarding has independent tasks; transfers and disk work must not block the GUI. Publisher trust is independent of community configuration. Use tracing. No blocking I/O in GUI or packet hot paths. Keep files grouped by intent, normally below 200 lines. Public library APIs are re-exported only through lib.rs.

## 3. Component Architecture
| File/Path | Responsibility | Key Pattern |
|---|---|---|
| `automation.rs` | Preserve a deferred automation boundary without a nonfunctional UI control | Typed boundary / explicit ownership |
| `commands.rs` | Dispatch typed user intent to domain operations | Typed boundary / explicit ownership |
| `control.rs`, `serving.rs` | Admit authenticated requests and serve short reads or bounded subscriptions | Idempotent job acceptance and per-caller permissions |
| `activity.rs` | Own live request and subscription holds, resident or room holds, and the accepted job count | Check the full grace interval and begin idle shutdown under the same short lock. Release a job after its terminal result is durable. |
| `service.rs`, `workers.rs` | Drain serialized mutations and parallel imports and publish shared state | Stale-write errors stay on their jobs and preserve active transfer progress |
| `configuration.rs`, `configuration/` | Validate versioned profile settings and reconcile external edits | Revision-guarded writes |
| `jobs.rs`, `jobs/` | Store accepted operations, terminal results and unread outcomes across restart | Apply the same notification filter to recovered jobs |
| `map_import.rs` | Publish the reviewed import and update the shared cache view | Verify the exact draft and destination |
| `community_client.rs` | Select a server, sign requests and refresh community data | Typed boundary / explicit ownership |
| `discord.rs` | Publish optional presence state to a persistent background worker | Typed boundary / explicit ownership |
| `discord_ipc.rs` | Maintain bounded Discord IPC framing, activity updates and heartbeat responses | Typed boundary / explicit ownership |
| `downloads.rs` | Cancel and bound source downloads; import verified files with attribution | Typed boundary / explicit ownership |
| `game_installs.rs` | Validate manual Steam/Epic selection and restore it across launches | Typed boundary / explicit ownership |
| `http.rs` | Bound community response bytes while streaming | Typed boundary / explicit ownership |
| `lib.rs` | Re-export the domain public API; keep implementation modules private | Typed boundary / explicit ownership |
| `lifecycle.rs` | Create/join/prepare/leave a room and own the independent TAP bridge | Typed boundary / explicit ownership |
| `network_diagnostics.rs` | Intent-scoped network diagnostics behavior; see its local contracts | Typed boundary / explicit ownership |
| `preferences.rs` | Persist selected install, favorites, recent imports and optional Discord preference | Typed boundary / explicit ownership |
| `runtime.rs` | Own the runtime state for rooms, maps, identity and coalesced views | Typed boundary / explicit ownership |
| `stats.rs` | Observe read-only local match events separately from map/network readiness | Typed boundary / explicit ownership |

## 4. Data Flow (Inbound/Outbound)
- Input: Versioned requests from authenticated profile clients, peer events, community responses and local Stats API.
- Processing: Validate -> verify/cache -> prepare via broker -> guide play -> observe -> restore; coalesce snapshots. The table identifies which component owns each step.
- Output: Versioned UI snapshots, peer commands, narrow broker requests and redacted diagnostics. Route effects back through the documented domain boundary; do not invert ownership.

## 5. Typical AI Task Patterns
When adding/refactoring components, update this table and runtime data flow in the same change. Preserve version/trust/recovery contracts and update behavioral tests when public behavior changes. Run cargo fmt, strict Clippy, relevant tests and xtask check. See MODULE-MODULARIZATION.md for justified size exceptions; do not compress unrelated responsibilities to meet the count.

Run `cargo test -p rl-engine --locked`. The package and its integration tests should pass.

# AGENTS.md: crates/transport/src

## 1. Identity & Context
Inherits [transport parent instructions](../AGENTS.md) and the grand strategy in root ARCHITECTURE.md. Role: Encrypted room admission, map synchronization and Ethernet forwarding. Scope: the components listed below; delegate neighboring responsibilities to their owning domain.

## 2. Invariants & Constraints
Eight members maximum. Bound all queues, datagrams and reassembly. No implicit public relay, packet logging or general LAN access. Use tracing. No blocking I/O in GUI or packet hot paths. Keep files grouped by intent, normally below 200 lines. Public library APIs are re-exported only through lib.rs.

## 3. Component Architecture
| File/Path | Responsibility | Key Pattern |
|---|---|---|
| `assets.rs` | Serve manifest-listed files and verify staged reliable transfers | Typed boundary / explicit ownership |
| `client.rs` | Authenticate host, receive state and synchronize the selected map | Typed boundary / explicit ownership |
| `endpoint.rs` | Configure iroh identity, AWS-LC provider and explicit relays | Typed boundary / explicit ownership |
| `filter.rs` | Restrict Ethernet traffic to room ARP and source-validated game UDP | Typed boundary / explicit ownership |
| `frames.rs` | Fragment to negotiated limits and bound/expire reassembly | Typed boundary / explicit ownership |
| `host.rs` | Authorize admissions and own authoritative membership/forwarding state | Typed boundary / explicit ownership |
| `lib.rs` | Re-export the domain public API; keep implementation modules private | Typed boundary / explicit ownership |
| `peer.rs` | Read/write bounded control and fragment/filter datagrams; collect metrics | Typed boundary / explicit ownership |
| `session.rs` | Own room channels, cancellation and host/client task lifetime | Typed boundary / explicit ownership |

## 4. Data Flow (Inbound/Outbound)
- Input: Explicit endpoint/relay configuration, invite, session commands and TAP frames.
- Processing: Authenticate Hello; assign unique slots; prioritize control/datagrams; verify reliable map streams. The table identifies which component owns each step.
- Output: Authoritative room snapshots, verified map events, metrics and filtered Ethernet frames. Route effects back through the documented domain boundary; do not invert ownership.

## 5. Typical AI Task Patterns
When adding/refactoring components, update this table and runtime data flow in the same change. Preserve version/trust/recovery contracts and update behavioral tests when public behavior changes. Run cargo fmt, strict Clippy, relevant tests and xtask check. See MODULE-MODULARIZATION.md for justified size exceptions; do not compress unrelated responsibilities to meet the count.

Run `cargo test -p rl-transport --locked`. The package and its integration tests should pass.

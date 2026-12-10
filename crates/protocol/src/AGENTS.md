# AGENTS.md: crates/protocol/src

## 1. Identity & Context
Inherits [protocol parent instructions](../AGENTS.md) and the grand strategy in root ARCHITECTURE.md. Role: Versioned serialization and validation contracts. Scope: the components listed below; delegate neighboring responsibilities to their owning domain.

## 2. Invariants & Constraints
No OS effects. Validate before allocation or use; keep peer, broker and publisher trust separate. Use tracing. No blocking I/O in GUI or packet hot paths. Keep files grouped by intent, normally below 200 lines. Public library APIs are re-exported only through lib.rs.

## 3. Component Architecture
| File/Path | Responsibility | Key Pattern |
|---|---|---|
| `app.rs` | Hold presentation state and typed command/snapshot envelopes | Typed boundary / explicit ownership |
| `operations.rs`, `control.rs` | Define commands, input schemas and typed control messages for all clients | `AppCommand::passive` controls native attachment. Both network diagnostics and report exports require a running engine. No-argument operations reject extra fields, including through direct IPC. |
| `jobs.rs` | Publish engine job outcomes, retained history pages and reviewed import data | Pass a page's optional continuation back to `list_jobs`. Drafts expose the reviewed cached metadata and whether the destination changed since review. |
| `community.rs` | Intent-scoped community behavior; see its local contracts | Typed boundary / explicit ownership |
| `framing.rs` | Reject oversized frames before allocation; serialize bounded JSON | Typed boundary / explicit ownership |
| `invite.rs` | Encode/decode versioned endpoint identity and room access secret | Typed boundary / explicit ownership |
| `lib.rs` | Re-export the domain public API; keep implementation modules private | Typed boundary / explicit ownership |
| `manifest.rs` | Canonical map identity, package metadata and safe relative paths | Typed boundary / explicit ownership |
| `release.rs` | Publisher metadata contracts or offline qualified release packaging | Typed boundary / explicit ownership |
| `room.rs` | Room membership, settings, admission and network-metric contracts | Typed boundary / explicit ownership |

## 4. Data Flow (Inbound/Outbound)
- Input: GUI commands, peer data, community DTOs and publisher metadata.
- Processing: Validate versions, identities, paths, sizes and bounded frames. The table identifies which component owns each step.
- Output: Typed messages/manifests and actionable validation errors. Route effects back through the documented domain boundary; do not invert ownership.

## 5. Typical AI Task Patterns
When adding/refactoring components, update this table and runtime data flow in the same change. Preserve version/trust/recovery contracts and update behavioral tests when public behavior changes. Run cargo fmt, strict Clippy, relevant tests and xtask check. See MODULE-MODULARIZATION.md for justified size exceptions; do not compress unrelated responsibilities to meet the count.

Run `cargo test -p rl-protocol --locked`. The package and its integration tests should pass.

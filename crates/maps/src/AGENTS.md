# AGENTS.md: crates/maps/src

## 1. Identity & Context
Inherits [maps parent instructions](../AGENTS.md) and the grand strategy in root ARCHITECTURE.md. Role: Verified map storage and journaled game-file transactions. Scope: the components listed below; delegate neighboring responsibilities to their owning domain.

## 2. Invariants & Constraints
No unjournaled game replacement. Preserve unknown external changes. Cache deletion must never reach game backups or original imports. Use tracing. No blocking I/O in GUI or packet hot paths. Keep files grouped by intent, normally below 200 lines. Public library APIs are re-exported only through lib.rs.

## 3. Component Architecture
| File/Path | Responsibility | Key Pattern |
|---|---|---|
| `archive.rs` | Validate bounded ZIP entries and extract only map packages | Typed boundary / explicit ownership |
| `bounded_copy.rs` | Reject file growth beyond the declared copy limit | Typed boundary / explicit ownership |
| `cache/` | Cache subdomain; inherits these constraints and refines components locally | Typed boundary / explicit ownership |
| `cache.rs` | Import, verify and address content-hashed map packages | Typed boundary / explicit ownership |
| `catalog.rs` | Read documented permitted catalog metadata and retain attribution | Typed boundary / explicit ownership |
| `game_revision.rs` | Intent-scoped game revision behavior; see its local contracts | Typed boundary / explicit ownership |
| `hash.rs` | Stream SHA-256 and durable atomic metadata/copy primitives | Typed boundary / explicit ownership |
| `journal.rs` | Durable transaction/recovery records and conflict reports | Typed boundary / explicit ownership |
| `lib.rs` | Re-export the domain public API; keep implementation modules private | Typed boundary / explicit ownership |
| `transaction/` | Transaction subdomain; inherits these constraints and refines components locally | Typed boundary / explicit ownership |
| `transaction.rs` | Back up original game packages before guarded replacement/restoration | Typed boundary / explicit ownership |

## 4. Data Flow (Inbound/Outbound)
- Input: Local file/folder/ZIP imports, catalog downloads and authenticated peer assets.
- Processing: Bound extraction/copying, hash a canonical manifest, stage/cache, backup and journal replacements. The table identifies which component owns each step.
- Output: Verified map IDs and guarded prepare/restore reports. Route effects back through the documented domain boundary; do not invert ownership.

## 5. Typical AI Task Patterns
When adding/refactoring components, update this table and runtime data flow in the same change. Preserve version/trust/recovery contracts and update behavioral tests when public behavior changes. Run cargo fmt, strict Clippy, relevant tests and xtask check. See MODULE-MODULARIZATION.md for justified size exceptions; do not compress unrelated responsibilities to meet the count.

Run `cargo test -p rl-maps --locked`. The package and its integration tests should pass.

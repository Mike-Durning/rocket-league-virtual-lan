# AGENTS.md: crates/community/src

## 1. Identity & Context
Inherits [community parent instructions](../AGENTS.md) and the grand strategy in root ARCHITECTURE.md. Role: Self-hosted directory, app identities/social state, catalog and optional relay. Scope: the components listed below; delegate neighboring responsibilities to their owning domain.

## 2. Invariants & Constraints
No application update authority. Friends preserve another identity's block. Keep OAuth/TLS secrets server-side. Public operation needs bounded load and bandwidth controls. Use tracing. No blocking I/O in GUI or packet hot paths. Keep files grouped by intent, normally below 200 lines. Public library APIs are re-exported only through lib.rs.

## 3. Component Architecture
| File/Path | Responsibility | Key Pattern |
|---|---|---|
| `auth.rs` | Consume short-lived one-use challenges and verify signed body-bound mutations | Typed boundary / explicit ownership |
| `config.rs` | Validate explicit operator endpoints, catalogs, TLS and relay settings | Typed boundary / explicit ownership |
| `friendships.rs` | Atomically mutate both friend records without erasing another player's block | Typed boundary / explicit ownership |
| `lib.rs` | Re-export the domain public API; keep implementation modules private | Typed boundary / explicit ownership |
| `oauth.rs` | Bind Discord OAuth state to an app identity and keep client secrets server-side | Typed boundary / explicit ownership |
| `request_budget.rs` | Intent-scoped request budget behavior; see its local contracts | Typed boundary / explicit ownership |
| `rooms.rs` | Public directory room validation/listing/membership selection | Typed boundary / explicit ownership |
| `routes.rs` | Compose versioned community HTTP routes and bounded request bodies | Typed boundary / explicit ownership |
| `serving.rs` | Bind TLS directory and configured embedded relay with graceful lifetime | Typed boundary / explicit ownership |
| `social.rs` | Authorize profile, friends and operator moderation operations | Typed boundary / explicit ownership |
| `state.rs` | Own community runtime state, bounded challenges and client lifetime | Typed boundary / explicit ownership |
| `store.rs` | Own redb transactions and persisted JSON records | Typed boundary / explicit ownership |

## 4. Data Flow (Inbound/Outbound)
- Input: HTTPS directory requests, signed mutations, OAuth callback and explicit operator config.
- Processing: Consume one-use challenges, authorize mutations, persist in redb, expire room listings, moderate. The table identifies which component owns each step.
- Output: Bounded directory/catalog/friend responses and configured relay service. Route effects back through the documented domain boundary; do not invert ownership.

## 5. Typical AI Task Patterns
When adding/refactoring components, update this table and runtime data flow in the same change. Preserve version/trust/recovery contracts and update behavioral tests when public behavior changes. Run cargo fmt, strict Clippy, relevant tests and xtask check. See MODULE-MODULARIZATION.md for justified size exceptions; do not compress unrelated responsibilities to meet the count.

Run `cargo test -p rl-community --locked`. The package and its integration tests should pass.

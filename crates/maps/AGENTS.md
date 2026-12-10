# AGENTS.md: maps

## 1. Identity & Context
Follow the [parent guidance](../AGENTS.md). Role: Verified map storage and journaled game-file transactions. Scope: this domain's contracts and effects only.

## 2. Invariants & Constraints
No unjournaled game replacement. Preserve unknown external changes. Cache deletion must never reach game backups or original imports. Performance is mandatory. Use tracing; expose library APIs through lib.rs; keep intent-scoped source files normally below 200 lines.

## 3. Component Architecture
`src/` owns production behavior; source-level AGENTS.md lists components. Contract/recovery/network tests stay with their owner or in tests/.

## 4. Data Flow (Inbound/Outbound)
- Input: Local file/folder/ZIP imports, catalog downloads and authenticated peer assets.
- Processing: Bound extraction/copying, hash a canonical manifest, stage/cache, backup and journal replacements.
- Output: Verified map IDs and guarded prepare/restore reports.

## 5. Typical AI Task Patterns
Preserve the runtime boundaries in ARCHITECTURE.md. Update module context and data flow with structural changes; run applicable behavior tests and workspace checks. Report unverified external integration honestly.

Run `cargo test -p rl-maps --locked`. The package and its integration tests should pass.

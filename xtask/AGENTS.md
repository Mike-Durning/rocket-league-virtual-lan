# AGENTS.md: xtask

## 1. Identity & Context
Follow the [parent guidance](../AGENTS.md). Role: Build hygiene, dependency inventory, benchmark and offline release packaging. Scope: this domain's contracts and effects only.

## 2. Invariants & Constraints
Never install drivers, change game files or publish. Do not treat evidence file presence or synthetic timing as real acceptance evidence. Performance is mandatory. Use tracing; expose library APIs through lib.rs; keep intent-scoped source files normally below 200 lines.

## 3. Component Architecture
`src/` owns production behavior; source-level AGENTS.md lists components. Contract/recovery/network tests stay with their owner or in tests/.

## 4. Data Flow (Inbound/Outbound)
- Input: Explicit developer command and recorded release inputs.
- Processing: Check module docs/size; collect licenses/checksums; microbenchmark; validate/sign qualified payloads.
- Output: Check results, inventory, unqualified candidate or signed offline release folder.

## 5. Typical AI Task Patterns
Preserve the runtime boundaries in ARCHITECTURE.md. Update module context and data flow with structural changes; run applicable behavior tests and workspace checks. Report unverified external integration honestly.

Run `cargo run -p xtask --locked -- check`. Follow the [build and package procedures](../docs/BUILDING.md) for changes to artifact paths or packaging.

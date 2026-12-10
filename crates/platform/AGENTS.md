# AGENTS.md: platform

## 1. Identity & Context
Follow the [parent guidance](../AGENTS.md). Role: Windows effects and privileged broker boundary. Scope: this domain's contracts and effects only.

## 2. Invariants & Constraints
Confine unsafe code to documented Windows FFI. Authenticate both IPC ends. Never accept arbitrary shell commands or protected write targets. Performance is mandatory. Use tracing; expose library APIs through lib.rs; keep intent-scoped source files normally below 200 lines.

## 3. Component Architecture
`src/` owns production behavior; source-level AGENTS.md lists components. Contract/recovery/network tests stay with their owner or in tests/.

## 4. Data Flow (Inbound/Outbound)
- Input: Validated installs, typed broker requests, explicit setup actions and local observations.
- Processing: Discover/launch, authenticate local components, journal effects, configure only the owned adapter/rule, stage signed updates.
- Output: Typed broker replies, transferred TAP handles, local observations and recovery outcomes.

## 5. Typical AI Task Patterns
Preserve the runtime boundaries in ARCHITECTURE.md. Update module context and data flow with structural changes; run applicable behavior tests and workspace checks. Report unverified external integration honestly.

Run `cargo test -p rl-platform --locked`. The package and its integration tests should pass.

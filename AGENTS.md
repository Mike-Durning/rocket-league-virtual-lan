# AGENTS.md: Rocket League LAN Companion

## 1. Identity & Context
- Role: independently implemented Rust LAN companion, Rust community servers and egui desktop.
- Scope: follow ARCHITECTURE.md. Windows x64 Steam/Epic client; Windows/Linux community servers. Guided LAN menus; background game automation is deferred.

## 2. Invariants & Constraints
- Performance is mandatory. No blocking I/O in GUI or packet hot paths; use tracing, not print logging.
- Keep responsibilities semantic and files below 200 lines where sensible. Explain exceptions; never split solely to game line counts.
- Public library APIs are re-exported through lib.rs; implementation modules remain private.
- Every source directory, including nested modules, must have AGENTS.md. Update it when files/responsibilities/data flow change.
- Never modify installed game files without a durable, verified backup and guarded recovery. Never overwrite external changes during restoration.
- Peer/community input is untrusted. Publisher update keys are a separate trust root. Privileged IPC has a small typed allowlist and authenticated clients.
- Do not install drivers, run elevated services, modify firewall rules, publish releases or launch game matches as incidental build/test steps. Explicit integration commands perform those operations.
- Record test evidence honestly. No claimed game compatibility, signing, performance qualification or release readiness without actual measurements.

## 3. Component Architecture
See ARCHITECTURE.md for domain ownership. Binaries are composition roots; library domains own behavior. Generated dependencies/build outputs are excluded from source modularization limits.

Follow the [Technology Research project guide](<../Technology Research/STARTING-A-PROJECT.md>). Record the behavior and verification of each accepted decision in [Companion architecture decisions](docs/ADR-ADOPTION.md).

## 4. Data Flow
Input: GUI commands, CLI, peer handshakes and selected community APIs. Processing: validate -> orchestrate -> verify/cache -> prepare -> connect -> observe. Output: bounded events/snapshots, authenticated network traffic, journaled file effects, recovery and diagnostics.

## 5. Typical AI Task Patterns
When refactoring, update module instructions and architectural flow in the same change. Run cargo fmt, clippy, contract/recovery/network tests, and xtask checks. Preserve protocol compatibility or bump the major protocol explicitly. Do not add a native runtime/dependency without discussing it with the project owner.

Native dependency decision: on 2026-10-24 the project owner approved upstream ring in addition to AWS-LC and signed TAP, preserving unmodified iroh. Keep application TLS/QUIC explicitly configured for AWS-LC and include all native dependency notices. Background game automation remains deferred.

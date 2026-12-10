# Module modularization

Each domain is a small library behind lib.rs. Split by intent (archive extraction, cache storage, transaction recovery, peer admission, frame reassembly), not arbitrary file fragments. All source folders inherit root AGENTS.md and refine their own invariants and data flow.

Run `cargo run -p xtask -- check` to check instructions and source size. Files over 200 lines must have a documented exception in this document. Generated files and Cargo.lock are excluded. Current exceptions: none.

Update ARCHITECTURE.md when a runtime boundary or direction of data flow changes. Module AGENTS.md follows the supplied five-section template and lists current components. Tests for behavior belong next to its owner or in integration tests, not mixed into production orchestration.

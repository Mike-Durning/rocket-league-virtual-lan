# AGENTS.md: xtask/src

## 1. Identity & Context
Inherits [xtask parent instructions](../AGENTS.md) and the grand strategy in root ARCHITECTURE.md. Role: Build hygiene, dependency inventory, benchmark and offline release packaging. Scope: the components listed below; delegate neighboring responsibilities to their owning domain.

## 2. Invariants & Constraints
Never install drivers, change game files or publish. Do not treat evidence file presence or synthetic timing as real acceptance evidence. Use tracing. No blocking I/O in GUI or packet hot paths. Keep files grouped by intent, normally below 200 lines. Public library APIs are re-exported only through lib.rs.

## 3. Component Architecture
| File/Path | Responsibility | Key Pattern |
|---|---|---|
| `benchmark.rs` | Measure isolated frame fragmentation/reassembly without claiming game performance | Typed boundary / explicit ownership |
| `build_paths.rs` | Read Cargo's effective target directory and locate versioned qualification and distribution output under `.local/packages/` | The browser builder, Dev coordinator, MSI and release packagers share these paths. |
| `checks.rs` | Check source module instructions and documented line-count exceptions | Typed boundary / explicit ownership |
| `main.rs` | Select the checkout and dispatch build commands | `--checkout DIRECTORY` selects an existing companion source tree for an isolated verification run. |
| `web.rs` | Build the selected WebAssembly module and its browser entry together | Ordinary release bundles use the paired entry. Development bundles include the measurement scripts and matching Rust feature. |
| `notices.rs` | Collect resolved dependency license metadata and available license texts | Typed boundary / explicit ownership |
| `package.rs` | Assemble the unqualified candidate with hashes, sources of license notices and dependency inventory | Serialize writers at the version directory. Complete staging before replacing the previous candidate. |
| `release/` | Release subdomain; inherits these constraints and refines components locally | Typed boundary / explicit ownership |
| `release.rs` | Publisher metadata contracts or offline qualified release packaging | Typed boundary / explicit ownership |

## 4. Data Flow (Inbound/Outbound)
- Input: Explicit developer command and recorded release inputs.
- Processing: Check module docs/size; collect licenses/checksums; microbenchmark; validate/sign qualified payloads. The table identifies which component owns each step.
- Output: Check results, inventory, unqualified candidate or signed offline release folder. Route effects back through the documented domain boundary; do not invert ownership.

## 5. Typical AI Task Patterns
When adding/refactoring components, update this table and runtime data flow in the same change. Preserve version/trust/recovery contracts and update behavioral tests when public behavior changes. Run cargo fmt, strict Clippy, relevant tests and xtask check. See MODULE-MODULARIZATION.md for justified size exceptions; do not compress unrelated responsibilities to meet the count.

Run `cargo run -p xtask --locked -- check`. Follow the [build and package procedures](../../docs/BUILDING.md) for changes to artifact paths or packaging.

# Building and qualifying a release

Use the committed Cargo.lock and rust-toolchain.toml (Rust 1.95.0). Windows x64 builds require the MSVC C++ toolchain and CMake for native cryptography. Linux server builds require a C compiler and CMake. Application/server source is Rust; signed TAP, AWS-LC and the explicitly approved upstream ring cryptography are native dependency exceptions.

## Local verification

```powershell
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo run -p xtask --locked -- check
cargo build --workspace --release --locked
cargo run -p xtask --release --locked -- bench
cargo run -p xtask --locked -- candidate
```

The module check enforces source files <=200 lines and an AGENTS.md in every source folder. The development candidate includes the six Windows client executables, the browser host and the community server, with checksums and license files from the Cargo source packages. Keep .local/target/release/*.pdb in the private symbol archive for every distributed build. Candidate builds are deliberately unqualified and contain no signed TAP package or publisher credentials.

Linux x64 server: `cargo build --release --locked -p rl-server`. The configured CI has a separate Linux test/build job. A configured job is not evidence that it has run. Use the same lockfile for Windows and Linux builds.

## Checkout-local Dev and browser review

Install the `wasm32-unknown-unknown` Rust target and a `wasm-bindgen-cli` version matching Cargo.lock. The current lock uses 0.2.129. Set `RLLAN_WASM_BINDGEN` to the matching executable when using a separate tools directory.

```powershell
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.129 --locked
cargo run -p xtask --locked -- dev
```

Dev watches the checkout's source and stages a complete native and WASM build under `.local/dev/runs`. The tray and browser share `.local/dev/profile`. Open the printed loopback link to pair the browser. A tab loads passively. Use **Start engine** to start the profile explicitly. An unsuccessful rebuild reports details in `.local/dev/build.log` and keeps the last working session. `xtask dev --once` builds and verifies a candidate then exits.

For a development preview run `cargo run -p xtask --locked -- web`. Pass the printed asset directory to `rl-preview --profile PROFILE --assets DIRECTORY`. On its loopback origin, `/?sample` shows sample maps and `/?setup` shows the shared setup screen. Compare `/?sample&benchmark&tracking=0` and `/?sample&benchmark&tracking=1` at the same window size for the 512-map rendering and picking measurements. Use `web --release --review-tools` for an optimized version of this development bundle. The ordinary `web --release` bundle contains the paired entry, bindings and WebAssembly module.

On a paired profile, open `/?latency` and alternate between **Play together** and **Map library**. The timing panel records each pointer release through the first animation frame after the destination controls have rendered. The engine reports its process ID and free import slots on each side of the transition. Compare an idle run with transitions where both status reads report zero free slots. Use the optimized WASM build for qualification.

For the loaded run, pair the browser to a disposable engine at `RUN_DIR/profile`. After collecting idle samples, run `python tests/architecture/browser_load.py --bin BIN_DIR --run-dir RUN_DIR --seconds 55` while using the browser. This stages a 1,025-file package through MCP, reads job progress through the CLI, and discards its own staged drafts after completion.

For the native measurement, run `python tests/architecture/native_input_contract.py --bin BIN_DIR --assets DIRECTORY --report REPORT.json` from the checkout on Windows. Supply the optimized Windows executables and a built browser asset directory for the paired API host. The fixture starts a temporary profile on an unshown desktop, moves keyboard focus between Play and Maps with the arrow keys, then presses Return. It records the time from Return to the destination heading's rendered pixels and the duration of the whole key sequence. The report includes the per-transition timings, API samples, machine and binary hashes. The loaded phase uses the same 65 MiB package and MCP workload as the browser test. To measure the Windows UI Automation Toggle path separately, pass `--input accessibility --seconds 120`.

For the executable contracts, build the workspace, then run `python tests/architecture/profile_contract.py --bin .local/target/debug`, `engine_load.py` and `lifecycle_contract.py` with the same arguments. Run `python tests/architecture/browser_contract.py --bin .local/target/debug --assets DIRECTORY` for the paired API and on-demand lifecycle. `--lifecycle-report FILE` saves the engine process IDs, job result and idle timings. `--startup-report FILE` records the engine and tray processes when MCP starts first. The Dev contract uses a temporary source copy and verifies an actual failing and repaired incremental build.

The profile contract compares every `rl-cli describe NAME` entry with both MCP tool catalogs. The paired API contract checks malformed operation arguments while the profile is stopped. Run `node --test tests/architecture/browser_transport.test.mjs` to verify how the browser transport forwards the server's validation and capacity errors to the UI.

Run `python tests/architecture/job_history_contract.py --bin .local/target/release --assets DIRECTORY --report .local/runs/job-history.json` with the directory printed by `xtask web --release`. It checks three pages across CLI, MCP and the paired browser API. To replay those pages through the shared activity controls, set `RLLAN_TEST_HISTORY_REPORT` to the report's absolute path and run `cargo test -p rl-desktop --lib inspect_and_mark_older_jobs_from_the_shared_activity_view`.

Run `python tests/architecture/tray_contract.py --bin .local/target/release --evidence RUN_DIRECTORY` in an active Windows 11 Explorer session with Python 3.11+, Pillow and Windows PowerShell. The fixture uses the pointer to select Open and Exit on its own notification icon. It saves one image per filter, checks the pixels against the unread count, and records window and engine process IDs before and after the menu actions.

Run `python tests/architecture/browser_fanout_contract.py --bin .local/target/release --assets DIRECTORY --report .local/runs/browser-fanout.json` to exercise browser event capacity against a headless profile. The report records the first event when attaching, how many updates each reader saw, whether their final views matched, and command latency while one reader paused.

On Windows, add `--native-lifecycle-report FILE` to `browser_contract.py` for foundation check 7. The test launches the normal companion frontend on an unshown desktop and starts MCP concurrently. It records the connected window and engine PIDs, disconnects the two fixture clients during an import, waits for the on-demand engine to exit, then verifies the job by ID through the CLI and paired browser API. It uses a temporary profile and requires a working graphics session.

Run `python tests/architecture/native_window_contract.py --bin .local/target/release --assets DIRECTORY --report FILE` on Windows with the asset directory printed by `xtask web --release`. The test uses UI Automation on a private desktop to change theme and page order, resize and minimize the window, and close it while an import is running. It verifies offline reopen, Reset from maximized and recovery from a saved position beyond the attached displays. The physical monitor-change check requires a separate run with an actual display configuration change.

For a coordinated monitor change, run `python -u tests/architecture/monitor_change_contract.py --bin .local/target/release --evidence RUN_DIRECTORY`. On the active Windows desktop the fixture changes its theme, saves a distinct size on the secondary display when available, closes, and verifies a first offline reopen. The `READY` message identifies the saved display. After the operator changes the Windows display layout, the fixture waits for a stable configuration, reopens the same profile offline and records its work area, client size and theme.

With two adjacent displays enabled, run `python tests/architecture/monitor_overlap_contract.py --bin .local/target/release --report RUN_DIRECTORY/overlap.json`. The fixture works on unshown Windows desktops and leaves the Windows display setup in place. It passes when the window reopens centered on the display that contained most of it before closing. Add `--saved-by PREVIOUS_BIN_DIRECTORY` to verify an existing build's saved preferences.

The [hosted Windows qualification](../.github/workflows/windows-display.yml) can change the resolution of a disposable VM in an interactive session. It probes the video modes before compiling, uses the same native controls and offline reopen check, and restores the VM's original resolution. The result in the job log includes the original and changed work areas, recovered window geometry, rendered theme and stopped engine status.

For foundation check 10, run `python tests/architecture/agent_trial.py prepare --bin .local/target/release --evidence RUN_DIRECTORY` using a new run directory. Give two fresh agents the same fixture path and goal, the same host and model settings, and their own assigned interface. From the prepared working directory, the recorder accepts CLI arguments as a JSON array or an MCP method and parameters as a JSON object on stdin. The `cli` and `mcp` modes record each interface's calls and displayed bytes. Run its `verify` mode after the agents finish to compare the cached files and stop the two engines. Record the host's tool-loading behavior and the context that contained each final verification result.

For the two rendered frontends, run `python -u tests/architecture/native_appearance_review.py --bin .local/target/release --assets DIRECTORY --report FILE` and open its pairing link in the Codex browser. The fixture prints which settings to change and which native edits to look for in the same tab. It uses its own profile and shuts down after the browser acknowledges the returned settings.

Add `--review-report PATH` to `browser_contract.py` to record Apply and Discard results collected after another draft is inspected, and the two previews produced when a competing import changes the destination. Set `RLLAN_TEST_REVIEW_REPORT` to the absolute path of that file, then run `cargo test -p rl-desktop --lib --locked paint_review_after_paired_engine_replies -- --ignored`. The test sends the captured replies through the shared egui screen, checks the painted draft labels and exercises the Update preview and Apply controls.

## Rendered UI smoke checks

Build the release workspace and run `cargo run -p xtask --locked -- web --release`. Use the printed directory as `NORMAL` in these commands. Each fixture creates its own profile. The native and paired runs require a Windows session with working graphics and use a private desktop on that session.

```powershell
python tests/architecture/native_window_contract.py --bin .local/target/release --assets NORMAL --report .local/runs/native-window.json
python -u tests/architecture/codex_browser_smoke.py --bin .local/target/release --assets NORMAL --report .local/runs/browser-smoke.json
python -u tests/architecture/codex_browser_smoke.py --paired --bin .local/target/release --assets NORMAL --report .local/runs/paired-smoke.json
```

For either browser command, open the printed private pairing link in the Codex built-in browser. In the test copy of the bundle the canvas exposes `data-smoke-targets` on `#companion`. Use the browser's Playwright controls to read the current viewport CSS coordinates for `nav.settings`, `appearance.order` and `appearance.order.play.down` and click each in turn. Scroll the settings pane as needed. Once Maps is first in the sidebar, reload and check that it is still first. Copy the canvas's `data-smoke-observations` JSON verbatim to the capture file printed by the fixture. The fixture checks the clicks, a new document, the engine's page order and the saved profile. For the paired run it then moves Play back to first through the native window. Read the updated attribute from the same browser document and copy it to the same file to finish the round trip.

Pull requests trigger the trusted base branch's dispatcher. Set the GitHub Actions repository variable `CODEX_BROWSER_ENVIRONMENT` to a Codex Cloud environment connected to this repository with Browser Use and the locked build toolchain available. Provision a dedicated CI identity with access to that environment and configure its credential as the Actions secret `CODEX_CI_ACCESS_TOKEN`. The dispatcher sends the pull-request commit and a per-run identifier, and checks both against the returned result. A missing environment, missing identity or missing browser result fails the check. Run the native and paired checks when the covered behavior changes and during release qualification. [Workflow](../.github/workflows/codex-browser.yml)

To inspect release contents, also build `cargo run -p xtask --locked -- web --release --review-tools` and use its printed directory as `DEVELOPMENT`. Run `python tests/architecture/browser_artifact_contract.py --bin .local/target/release --normal NORMAL --development DEVELOPMENT --report .local/runs/normal-startup.json`. This compares both bundles and starts the ordinary host and engine with only the copied release binaries on PATH. Pass `--native` on Windows to launch the desktop under the same conditions. Use the MSI procedure below to inspect the installed payload.

## Repository layout and cleanup

The checkout uses its existing ignored `.local/` directory for new generated files. Cargo reads the default target directory from `.cargo/config.toml`. The package and browser builders ask Cargo for its effective target directory, including a caller's `CARGO_TARGET_DIR` override.

| Paths | Owner and lifetime |
| --- | --- |
| `apps/`, `crates/`, `xtask/`, `tests/` | Application entry points, libraries, build tooling and cross-client fixtures. Each source guide links to its parent and verification. |
| `packaging/`, `config/`, `docs/` | Maintained Windows installer inputs, community configuration examples and operating guides. The two release JSON examples moved from the root to `packaging/windows/`. Candidate and release packages still ship both examples at their root. |
| `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `.cargo/`, `.github/`, `.gitattributes`, `.gitignore` | Cargo, Rust, CI and Git discover these paths. |
| `README.md`, `AGENTS.md`, `ARCHITECTURE.md`, `IMPLEMENTATION-STATUS.md`, `MODULE-MODULARIZATION.md` | Reader entry points, the evidence ledger and the exceptions consumed by the module check. |
| `LICENSE-APACHE`, `LICENSE-MIT`, `THIRD-PARTY-NOTICES.md` | Maintained legal inputs shipped with the Windows packages. |
| `.local/target/`, `.local/dev/bundles/web-*/` | Rebuildable compiler output and generated browser bundles. Use `cargo clean` for compiler output. Stop a bundle's own preview host before clearing its directory. Rebuild the bundle with `cargo run -p xtask --locked -- web`. |
| `.local/dev/profile/`, `.local/dev/runs/`, `.local/runs/` | Retained Dev application state, promoted executable sets and recorded verification runs. Build cleanup preserves these. The installed client uses its per-user profile. |
| `.local/packages/` | Dependency inventory, private symbols and versioned packages. Qualification candidates and fixture installers live under `qualification/VERSION/`. Signed payloads and installers live under `distribution/VERSION/`. |
| Historical `dist/` and `target/` | Existing evidence links, installer artifacts and already-running sessions can still use their recorded paths. The default producers now write under `.local/`. |

An operator supplies ignored `release-input.json` and `qualification.json` at the root when signing. Installed profiles and signing keys have their own lifetimes. The candidate builder collects the dependency licenses in staging and replaces its version's candidate after assembly succeeds. Cargo needs the sources pinned in the complete lockfile for that inventory.

After `cargo run -p xtask --locked -- candidate`, run `python tests/architecture/candidate_contract.py --bin .local/target/release --report .local/runs/candidate.json` to check the packaged payloads and the failed-rebuild case.

To verify the layout, build the release workspace and run `python tests/architecture/layout_contract.py --bin .local/target/release --report .local/runs/layout.json`. Supply the matching wasm-bindgen and WiX tools as described in this guide. For a checkout-local .NET runtime, set `DOTNET_ROOT` to the directory containing `dotnet.exe`. The test builds and clears a fixture browser bundle, verifies the same job after an engine restart, and inspects a fixture MSI. The expected final line starts with `PASS browser bundle rebuild`. [Component task index](../README.md#development-guides) · [Adoption evidence](ADR-ADOPTION.md)

## Per-user MSI

Use WiX v5 and its .NET runtime. Set `RLLAN_WIX` to select the executable. `xtask msi --development --payload .local/target/debug` assembles a development MSI. `--fixture` selects an isolated product family, protocol and shortcut for the registration test. Register it explicitly with `tests/architecture/msi_contract.ps1 -Msi PATH -RegisterFixture`. The client MSI installs under LocalAppData and includes the CLI, launcher, desktop, engine, setup and broker binaries. The separate network setup owns the privileged service and driver installation.

To check the packaged headless client, build a fixture MSI from `.local/target/release`. Run `python tests/architecture/msi_payload_contract.py --msi PATH --bin .local/target/release --report .local/runs/msi-payload.json`. The check extracts the embedded files in a temporary folder, verifies all six executable hashes and runs the CLI and both MCP modes against their packaged engine. The report includes the engine image path read from Windows.

## Publisher build and offline packaging
Set RLLAN_PUBLISHER_KEY to the hex Ed25519 public key and RLLAN_UPDATE_URL to the HTTPS signed-envelope feed before rebuilding. These are compiled trust inputs, separate from community configuration. Code-sign all six client executables with the publisher's Authenticode certificate. Retain the signed binaries exactly; Authenticode signing changes their hashes.

Copy `packaging/windows/release-input.example.json` to `release-input.json` at the root. Supply a trailing-slash HTTPS component base URL, a monotonically increasing sequence, a future Unix expiry, the exact signed driver INF/CAT/SYS directory and its corresponding source directory. Copy `packaging/windows/qualification.example.json` to `qualification.json` at the root only after executing the acceptance scenarios. Each evidence value must point to an existing recorded evidence file.

Set RLLAN_SIGNING_KEY_FILE to a protected file containing the private 32-byte Ed25519 seed as hex. Never put it in the repository or diagnostic exports. Run `cargo run -p xtask --release --locked -- release`. It verifies the key against the compiled trust root, Authenticode signatures, required evidence paths and component hashes, then writes .local/packages/distribution/VERSION/payload/release.json and matching payloads. It does not publish or upload anything. Protect the offline signing environment; the command cannot attest that manually supplied game/performance evidence is truthful.

Host release.json at the configured publisher feed and the exact signed components at their manifest URLs only after separate release approval. Use immutable URLs and retain previous healthy releases. Test invalid signatures, expired/replayed sequences, interrupted downloads, insufficient disk, a broker failure and a desktop startup failure. A failed activation retains the highest observed sequence and falls back through the stable launcher/service supervisor.

## Reproduction and dependency updates
Record the source commit, Rust/MSVC/CMake versions, environment, dependency inventory and binary checksums. Rebuild in a clean path/machine with the same toolchain and lockfile; compare unsigned build artifacts before code signing. Bit-for-bit reproducibility has not yet been established. Signing timestamps and debug paths require separate treatment.

Update one dependency family at a time; review purpose, license and native components with `cargo tree -i NAME` and `xtask inventory`. Re-run contracts, malformed input, recovery, direct/relay integration and clean-machine qualification after relevant updates. The pinned iroh-relay server and ACME dependency activate ring; this was explicitly approved rather than patched out of upstream. Keep AWS-LC selected explicitly for application TLS/QUIC providers.

The packaging tools honor CARGO_TARGET_DIR. Use a separate target directory when a preview binary from another build is still running; do not stop or replace a user-controlled preview to unblock a build. The egui AccessKit bridge is enabled for native accessibility.

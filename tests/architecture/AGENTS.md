# Architecture acceptance

The rendered smoke fixture runs the compiled web app in the local Codex browser against a disposable headless engine and optionally a real Windows window. `codex_smoke_entry.js` observes trusted input only in the test copy. `codex_browser_smoke.py` checks the browser observations against the engine and disk. `browser_artifact_contract.py` inspects the ordinary bundle and launches release binaries with a runtime-only search path. [Rendered UI procedures](../../docs/BUILDING.md#rendered-ui-smoke-checks)

`layout_contract.py` copies maintained files to a disposable checkout, rebuilds a browser bundle after clearing it and verifies the same saved map job through CLI, MCP and the paired API. It assembles and inspects a fixture MSI and checks work-directory ignore rules.

`candidate_contract.py` checks the eight real binary hashes, both packaged examples and the dependency inventory. It then gives a separate checkout an incomplete build and verifies that the previous qualification candidate survives.

`msi_payload_contract.py` extracts the fixture MSI's six client executables, compares their hashes with the supplied build and runs the profile contract from those extracted files. The contract checks the running engine's executable path and exchanges a diagnostic job between MCP and CLI. [Installer procedure](../../docs/BUILDING.md#per-user-msi)

Follow the [parent guidance](../AGENTS.md).

These tests invoke packaged-style executables through public entry points against new temporary profiles. Observe actual process IDs, guest outcomes and saved state. Never use the normal installed profile, driver, broker or game as a fixture.

`browser_contract.py` exercises the paired host, two event readers and startup. `client_parity.py` compares reads, denied placement writes and failed validation across CLI, MCP and the paired host. `browser_load.py` supplies MCP import work for the Codex browser's opt-in navigation measurements. Pass the directory of a dedicated test profile. It discards only drafts created by that run.

`client_parity.py` also checks all ten passive operations while stopped and verifies a diagnostic file from each interface after Start. The fixture writes reports in its own temporary directory.

`browser_fanout_contract.py` fills the paired host's event slots, pauses one TCP reader while two others consume settings changes, and checks each reader against the final engine snapshot. It also checks the first event after a headless start, shutdown and external restart.

`agent_trial.py` prepares equivalent fixture profiles and records each fresh agent's CLI arguments or MCP request and displayed result. The verifier reads each library and checks the bytes in its cache. `monitor_layout.py` reads attached Windows displays for the monitor fixtures. `monitor_change_contract.py` saves the fixture window on the primary or explicitly named display. It verifies offline reopen, Reset and resizing after an actual layout change.

`monitor_overlap_contract.py` tests a window that crosses two adjacent monitor work areas. On unshown Windows desktops, the writer saves the real window and the reader reopens it offline. Supply an earlier build as the writer to cover existing preferences.

`argument_contract.py` checks rejected operation inputs across the direct CLI, stateless MCP and paired HTTP while the engine is stopped. `profile_contract.py` compares every CLI operation description and input schema with both MCP discovery modes. `node --test tests/architecture/browser_transport.test.mjs` checks delivery of typed HTTP errors to the Rust UI callback.

`observe_native.ps1` reads the titled window, process memory and retained job for a specified fixture. Its measurements are separate from browser observations.

`browser_contract.py` also runs `on_demand_contract.py` against its paired host. A Windows process handle observes shutdown without extending the idle grace. The test checks the staged draft on disk after all active clients disconnect, then wakes the engine by querying the job ID through the CLI.

`browser_start_contract.py` covers the ordering where MCP starts the profile first. It inspects Windows process IDs before and after explicit browser Start with tray-only startup selected, and verifies a repeated Start keeps the same shell.

`native_on_demand.py` races the real Windows frontend and MCP on an empty process set. `private_desktop.py` creates an unshown desktop for the fixture and owns its shell process handle. Check the painted window, client release, subsequent import completion and recovery through CLI and paired API.

`paired_host.py` opens an authenticated loopback host for a fixture profile. `native_window_contract.py` uses it to verify native appearance, warm activation, close, offline reopen and job recovery. `native_window.py` checks the window owner before resizing or moving it. `native_appearance.ps1` operates accessible controls under that window on the test desktop. It reads sidebar order from the rendered toggle bounds.

`job_history_contract.py` verifies multiple pages across the paired API, CLI and fresh MCP with each tray filter, a concurrent insertion, and a restart. The captured pages can drive the shared egui history test. [Procedure](../../docs/BUILDING.md#checkout-local-dev-and-browser-review)

`tray_contract.py` and the monitor-change fixture use `InputDesktop` to run a disposable window on the active Windows desktop. `tray_controls.ps1` tracks the same Explorer icon across filters and selects visible menu items owned by the fixture shell. `tray_badge_capture.py` reads the painted digits from that button's screen bounds. [Procedure](../../docs/BUILDING.md#checkout-local-dev-and-browser-review)

`hosted_display.py` supplies the configuration change on a disposable GitHub-hosted Windows VM. It verifies a supported alternate resolution, reuses the ordinary offline-reopen procedure and restores the runner's original mode.

`native_appearance_review.py` coordinates visible Codex browser edits with the native controls on a separate profile. The final browser theme change acknowledges the native reply after the reviewer checks the rendered navigation.

`native_input_contract.py` compares native navigation with the engine idle and under MCP imports. On the private desktop, `navigation_controls.ps1` identifies sidebar tabs and observes keyboard focus. `native_navigation.py` moves focus with an arrow key and activates the tab with Return. Its optional accessibility mode times the Windows UI Automation Toggle call. `native_frame.py` reads the verified window's client pixels. Both paired status reads must show a full queue for a transition to enter the loaded comparison.

`review_replies.py` records two real draft inspections interleaved with Apply and Discard results and the previews of a changed cache destination. The shared egui test reads the `--review-report` transcript to verify the visible draft and available controls. See `docs/BUILDING.md` for the replay command.

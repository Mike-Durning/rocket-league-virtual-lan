# RL LAN Companion

An independently implemented Rust/egui custom-map LAN companion for Windows 10/11 x64. The project includes a desktop, separate engine, Windows broker, recovery launcher/setup and self-hostable community server.

**Development build.** Two real Rocket League clients played Rings on one Windows PC. The guest used the ordinary LAN browser. Independent-network gameplay through the companion's TAP adapter and reference-machine performance are still open. Host and join through the native LAN menus. [Game and recovery evidence](IMPLEMENTATION-STATUS.md)

## Build and run
Install the Rust 1.95 MSVC toolchain and Windows C++ build tools (AWS-LC and upstream ring use native cryptography). Then:

```powershell
cargo build --workspace
cargo test --workspace
cargo run -p xtask -- check
cargo run -p rl-desktop
```

The desktop expects `rl-engine.exe` alongside it, so build the workspace rather than only the UI. Libraries and release tooling are documented in ARCHITECTURE.md and domain AGENTS.md files. Developer builds can explore UI, map import, catalogs, community services and authenticated peer sessions without installing a driver.

`rl-cli list` lists the shared engine operations. `rl-cli describe stage_import` explains how to preview a map. CLI and MCP can use the same profile as the desktop. A returned job ID lets another client retrieve the outcome after the caller exits. Run `rl-cli mcp` for MCP stdio. The checkout-local native and browser development session runs with `cargo run -p xtask -- dev`. [Build and Dev instructions](docs/BUILDING.md)

## Test a guest on one Windows PC

Build the desktop, its engine and the standalone guest, then open the desktop.

```powershell
cargo build --locked -p rl-desktop -p rl-engine-worker -p rl-test-guest
.\.local\target\debug\rl-desktop.exe
```

In **Maps**, import a map or select an existing one with **Host this map**. On **Play**, choose **Create room**, then **Copy invitation**. Leave the room open. Run this from a PowerShell window in the project folder.

```powershell
Get-Clipboard -Raw | .\.local\target\debug\rl-test-guest.exe
```

You can also open `rl-test-guest.exe` and paste the invitation at its prompt. Watch **Players** for **Test Guest** to appear, leave and reappear. The guest starts with an empty temporary cache, checks each file against the host manifest, closes its connection, rejoins with the same identity and verifies the map again. The console reports the file count, byte count, map ID and final result. It exits successfully only after both visits pass. This room test runs without Rocket League, a virtual adapter or a second account.

## Playing
1. Install the client for the current Windows user with its x64 MSI. For virtual LAN play, explicitly run the separate network setup to install the broker and signed TAP driver. Source setup requires the signed INF and built client binaries.
2. Choose the detected Steam/Epic installation. Import a map or download one through a permitted catalog.
3. Create a room or paste `rllan://join/...`. Every participant needs the app. Configure a community relay for NAT-restricted connections.
4. Close Rocket League, prepare the virtual LAN/map, then launch the game.
5. Host: Play → Private Match → Create LAN Match, select Utopia Retro, choose matching settings and clear the password. Guests: Join LAN Match.
6. Leave the room and close Rocket League to complete restoration. External launcher changes are preserved and reported as conflicts.

Invitation strings contain room access secrets. Share them with intended players. Hash validation establishes matching files, not the safety or permission status of arbitrary community content.

## Community hosting
Copy `config/community.example.toml`, configure your HTTPS certificate/key, public URL, database, operator identities and optional relay. Run:

```powershell
rl-server --config community.toml
```

Communities own their directories, profiles, friends, moderation and curated catalogs. Optional Discord OAuth credentials belong only on the server. The `identify` scope links accounts; there is no Discord friend-list import. The built-in relay uses explicit configuration, never implicit public development infrastructure. A loopback-only HTTP configuration is available for local development.

## Updates and distribution
The stable launcher starts a versioned launcher, which opens the desktop immediately and checks for signed updates in the background. Updates download changed components, wait for a closed game and idle session, switch version directories, and qualify startup health. Failed startup can roll back while retaining the highest observed release sequence.

Development builds have no publisher key/feed and cannot auto-update. Before production builds set `RLLAN_PUBLISHER_KEY` (hex Ed25519 public key) and `RLLAN_UPDATE_URL` (HTTPS signed-envelope URL). Keep signing private keys outside the repository. Community servers are never update trust roots. Optimized unsigned installers refuse installation; debug setup is for explicit development use.

```powershell
cargo build --workspace --release
cargo run -p xtask -- candidate
cargo run -p xtask -- inventory
cargo run -p xtask -- bench
```

`candidate` creates an explicitly unqualified build inventory. `packaging/windows/qualification.example.json` lists required evidence. Release signing, the signed TAP package/corresponding source, Authenticode credentials, Linux server builds, two-PC game tests and reference-machine measurements remain public-release prerequisites. No command publishes a release or automatically installs drivers during tests.

## Development guides

| Task | Start here |
| --- | --- |
| Change how a map import is staged | [Shared operation](crates/protocol/src/operations.rs) · [Engine worker](crates/engine/src/workers.rs) · [Map storage](crates/maps/src/cache/drafts/AGENTS.md) |
| Find the same action in each client | [Shared desktop and browser form](apps/desktop/src/pages/import_form.rs) · [CLI invocation](apps/cli/src/invoke.rs) · [MCP stdio in rl-cli](apps/cli/src/mcp.rs) |
| Run the frontend against a headless profile | [Engine executable](apps/engine/src/main.rs) · [Dev and browser commands](docs/BUILDING.md#checkout-local-dev-and-browser-review) |
| Test a rendered preference change in Codex and Windows | [Browser, native and paired smoke checks](docs/BUILDING.md#rendered-ui-smoke-checks) |
| Build the Windows installer | [Installer inputs](packaging/windows/AGENTS.md) · [MSI procedure](docs/BUILDING.md#per-user-msi) |
| Find generated files or rebuild a browser bundle | [Repository layout and cleanup](docs/BUILDING.md#repository-layout-and-cleanup) |
| Operate a community server or qualify a match | [Server guide](docs/SELF_HOSTING.md) · [Protocol contracts](docs/PROTOCOLS.md) · [Qualification matrix](docs/QUALIFICATION.md) |

The first end-to-end release gate is a completed real-game match between independent networks. Do not treat UI readiness or a successful synthetic room as that evidence. No game files, driver, service or firewall were changed as a build/test side effect.

See [implementation status](IMPLEMENTATION-STATUS.md) for stage-by-stage evidence and unfinished acceptance work.

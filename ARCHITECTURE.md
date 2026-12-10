# Architecture

The [task index](README.md#development-guides) maps each client and engine operation to its owner. Cargo, Dev and packaging use the checkout's ignored work directory. The [layout guide](docs/BUILDING.md#repository-layout-and-cleanup) records which outputs can be rebuilt and where retained profiles and evidence live.

## Runtime boundaries
One independently runnable engine owns each profile's room, identity, map cache, settings and accepted jobs. The native graphics window, CLI, MCP adapter and paired browser call the same versioned application API. The profile lock elects the writer. Windows IPC verifies the user account and engine executable. The default engine stays resident after clients disconnect. Explicit shutdown drains accepted work. The on-demand idle grace starts when the last active request, live subscription, room or accepted job releases the engine. Switching from resident to on-demand also grants the full interval. Inspection and reconnection are passive.

The Windows tray shell owns activation and the graphics child. Minimize keeps the window warm. Close releases graphics resources. The normal window reopens centered on the Windows monitor containing the largest part of its saved rectangle. The desktop keeps the measured outer size in local preferences so it can make that choice offline. The native window and browser compile the same egui screens to WGPU and WebGPU. The checkout's loopback host pairs a browser origin with the selected profile and fans one engine subscription out to browser tabs.

The first browser reader waits for the selected engine to report its state. Each reader can skip intermediate snapshots and resume with the latest full view. A full event stream or a lost connection leaves the frontend waiting for updates. The sidebar offers Start after the local control API confirms that the profile is stopped.

The engine applies the profile's notification filter to unread job outcomes. All clients can page through every retained job using the engine's time-and-ID index. Each page contains up to 32 summaries. Inspect retrieves one job's full result. The shell reads the filtered count from snapshots. It shows single-digit counts on the tray icon, displays 9+ above nine, and gives the exact count in the tooltip. Left-click opens the companion. The context menu offers Open and Exit.

The shared egui renderer owns annotation IDs and clipped widget bounds. Its picker resolves the highest paint layer first, then the smallest target on that layer. The browser adapter translates the normalized bounds into viewport pixels for the Codex annotation surface. Selection updates the browser highlight. Application commands use the shared engine API.

The release web bundle starts the paired client. The development bundle also compiles sample data and performance measurements. Both use the same Rust UI and browser transport. The smoke fixture instruments a disposable copy of the release entry to observe trusted clicks, painted navigation order and reloads against a real engine. [Rendered UI checks](docs/BUILDING.md#rendered-ui-smoke-checks)

Collapsible settings and review sections keep their open state in egui. The shared disclosure control applies accessibility expand and collapse actions to that same state. Opening a section requires no engine request.

Explicit browser Start also verifies the selected profile's Windows shell. When MCP or the CLI has already started the engine, the browser can start the missing shell in the saved tray or window mode. Contacting an existing shell in that case preserves its current window state.

The shared command type defines accepted fields and generates the operation catalog. Clients reject malformed arguments before engine access. The CLI reports application errors as JSON on stdout. MCP preserves Invalid Params and includes the application code and retryability in `error.data`. The paired HTTP bridge returns typed JSON validation errors with HTTP 400 or 422, and the browser forwards those details to the view.

Network diagnostics and diagnostic exports attach to a running profile. After an explicit shutdown, both operations report the stopped state. Starting the profile makes diagnostic jobs available again.

The per-user MSI installs the client executables, Start menu shortcut and invitation handler. The separately installed Windows broker handles the adapter, guarded game-file transactions and publisher-authenticated machine updates. Community servers own their directories, catalogs, identities and optional iroh relays.

The standalone developer test guest accepts a desktop room invitation over standard input. It uses the public transport and map APIs, owns a temporary identity and cache, and opens two successive connections to the same host. It reports file verification and host admission on each visit. Its lifecycle is independent of the desktop, broker and installed game.

## Data flow
Invite/catalog/import -> typed command -> engine -> verified map manifest/cache -> broker transaction + TAP -> authenticated iroh room -> Rocket League native LAN menus. Session teardown -> adapter cleanup -> guarded map restoration -> state snapshot. Packet traffic never passes through egui. Progress is coalesced rather than emitted per packet. Room state is authoritative at the host. Host loss ends the room.

## Domains

A caller discovers operations from the protocol catalog. The engine durably records a request UUID and job before acknowledging a queued mutation. Two import workers and eight waiting imports run independently of the serialized room and settings commands. Short reads bypass these queues. Local imports and catalog downloads stage a private copy with a draft ID. Another client can inspect, edit, apply or discard that revision. Apply checks the staged bytes and the destination before publishing. Repeating an accepted request returns the original job.

The engine owns versioned `engine.json` and `frontend.json`. A typed save checks both the reviewed revision and current disk contents. External edits refresh the live snapshot. Local UI preferences support a stopped engine. Only the native graphics client can write window placement. [Architecture decisions and verification](docs/ADR-ADOPTION.md)

A stale edit is recorded on the submitting job. Other clients retain the current session status and transfer progress. The review UI tracks the requested draft ID and the revision on screen. A late reply for a different draft or older revision cannot close the current review or mark it stale. A conflict on the visible revision offers a fresh inspection. A completed import job links directly to its draft.

Each draft revision captures the destination manifest. Inspection reports the reviewed cached metadata and checks whether the destination changed. A reviewer can resubmit the same proposed fields through `edit_import` to capture the new destination in a fresh revision. The library changes only when that revision is applied.

| Domain | Owns | Must not own |
|---|---|---|
| protocol | Versioned commands, events, manifests, limits | OS or UI effects |
| maps | Hashing, safe imports, cache and durable recovery | Arbitrary protected writes |
| transport | Peer authentication, control, assets, bounded Ethernet datagrams | GUI and process injection |
| platform | Install discovery, launch, observation, TAP and broker | Community update trust |
| engine | Async orchestration and snapshots | UI thread or publisher keys |
| community | Directory, identities, friends, moderation, catalog, OAuth | Game simulation |
| distribution | Signed update verification, staging, rollback and setup | Room-server authority |
| desktop | egui presentation and interaction | Blocking I/O |
| CLI and MCP | Operation discovery, request formatting and stdio protocol handling | Job execution |
| preview | Paired loopback access, bounded event delivery and static WASM assets | Profile state |

## Performance
Bound queues, cache sizes, archive expansion and packet reassembly. Prioritize game traffic over assets. No per-packet logs, continuous minimized repainting, global routes, game hooks or injected DLLs. Unsafe code is confined to Windows FFI and documented at each use. Release targets are qualification gates, not measured results.

## Documentation inheritance
Root AGENTS.md defines policy. Each src directory and nested source domain has its own AGENTS.md with identity, invariants, components, data flow and refactoring guidance. Every structural change updates the corresponding documentation. See MODULE-MODULARIZATION.md for the enforcement command and exceptions.

## Integration and recovery refinements
Desktop deep links reach the selected tray shell through its authenticated per-profile activation pipe. The UI worker sends requests and observes snapshots. Engine control cancellation uses a generation channel. Map transfer workers and TAP forwarding run independently of GUI rendering. Discord IPC is an optional worker. The Stats API observes the local game WebSocket.

The broker records an adapter address lease before changing the network and recovers it on restart. Map recovery uses a separate durable journal and immutable original backups. Update payloads are bounded, staged and verified in protected storage before activation. The stable service supervises a versioned broker; the independent launcher supervises versioned desktop/engine components. Publisher update authorization is separate from community membership.

With a publisher key alone, Network Setup asks the protected launcher to locate the current user's Windows Installer registration and verify the installed MSI payload. A configured HTTPS feed instead allows automatic checks for signed updates. Both paths use the authenticated broker and require a newer version and higher signed sequence.

The launcher requests an idle engine stop before switching a protected release. A live room or accepted work defers the switch. The launcher holds the profile writer lock across activation or rollback and checks the expected version for health and recovery. The broker rejects the switch during a game or game-file transaction. An engine launched from an older protected version rechecks activation under the same lock before opening profile state. Rollback retains the previous healthy version and the highest observed sequence.

Caches are bounded: 512 maps / 20 GiB plus bounded staging, 128 decoded 160x90 thumbnails, bounded transfer/packet/control queues, 64 partial Ethernet frames with 100 ms expiry and a two-file engine log ring. Favorites and recent imports determine map-library ordering. User-initiated cache removal cannot affect an active room or the original import source. Production limits and fairness remain subject to recorded load/performance qualification.

The accepted native boundaries are the signed TAP driver, AWS-LC and upstream ring cryptography, plus normal Windows graphics/system APIs. Keep iroh/iroh-relay 1.4.1 unmodified. See docs/PROTOCOLS.md for message limits/trust boundaries, docs/SELF_HOSTING.md for infrastructure ownership and docs/QUALIFICATION.md for the uncompleted real-machine gates.

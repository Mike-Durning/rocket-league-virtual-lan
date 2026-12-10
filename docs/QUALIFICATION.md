# Qualification and measurements

Two real clients played Rings over the ordinary LAN on one Windows PC. A separate trial verified map transfer and relay recovery with generated traffic. The independent-network game, clean-machine installation and release gates remain open. Record successful scenarios in the qualification file with their supporting evidence. [Recorded results](../IMPLEMENTATION-STATUS.md)

## Local interface responsiveness

The development target for a warm status or job lookup is p95 below 100 ms, both idle and with the import queue saturated. Measure CLI process startup separately. The native and browser interaction target is p95 below 100 ms from an input event to its visible update. Record the machine, build mode, source package, sample counts and timings with each run. Rendering and gameplay have separate measurements.

On Windows 11 Pro with an i9-9900K and RTX 2060, the optimized Codex browser navigated between Play and Maps in 6.8 ms p95 across 25 idle clicks and 6.4 ms p95 across 38 queue-full clicks. Each measurement ended at the animation frame after the destination controls appeared. Paired status calls measured 6.0 ms p95 idle and 11.2 ms p95 during the queue-full samples. The headless engine admitted 44 imports of 65 MiB each and rejected four excess submissions with retryable busy. [Navigation samples](../dist/evidence/adr-qualification-20261209/browser-input-latency.json) · [Import workload](../dist/evidence/adr-qualification-20261209/browser-loaded-engine.json)

On the same machine, the optimized native window took 27.34 ms p95 from Return to the rendered page heading across 25 idle transitions and 51.93 ms p95 across 60 transitions bracketed by a full import queue. Including the arrow key that moved focus brought the two timings to 60.44 ms and 80.83 ms. Paired status took 25.40 ms and 24.75 ms p95. All 39 admitted imports staged their files and four excess requests received retryable busy. Starting a CLI process for each job lookup took 315.68 ms p95 across 99 calls. The native timings end when Windows returns the destination heading's pixels on the fixture desktop. [Native keyboard, API and workload samples](../dist/evidence/adr-qualification-20261209/native-keyboard-navigation.json)

The Windows UI Automation Toggle path exceeded the 100 ms input target on the unshown desktop. The p95 from the start of Toggle to matching pixels was 2,037.64 ms across 25 idle activations and 2,041.14 ms across 32 queue-full activations. The synchronous Toggle call itself took 2,015.50 ms and 2,015.31 ms p95. After Toggle returned, the heading pixels appeared within 21.77 ms and 27.30 ms p95. Foreground assistive-technology timing is unmeasured. [Native accessibility samples and call timings](../dist/evidence/adr-qualification-20261209/native-accessibility-latency.json)

## First critical gate: real network proof
Use two clean Windows 10/11 x64 PCs on separate internet connections. Record OS/game versions, Steam/Epic combinations, adapter/driver version, community/relay configuration and map manifest IDs. Import the same permitted custom map, prepare both PCs, create a native LAN match on Utopia Retro and discover/join it from the other PC. Complete a match. Repeat with direct paths unavailable and verify the relay path. Restore game files and compare original hashes. If discovery or gameplay fails, fix the integration before claiming playable support.

## Compatibility and failure matrix
- Two through eight real participants; Steam host/Epic guest, Epic host/Steam guest and same-launcher combinations.
- Host loss, guest reconnect, host kick/ban, community outage, NAT changes, conflicting VPN routes, packet loss/jitter, restricted MTU and sustained traffic.
- Missing/corrupt maps, malformed manifests/archives, nested/case-colliding paths, disk exhaustion, cancellation and external file changes.
- Kill the engine/broker or reboot during each file-transaction stage; preserve backups and unknown launcher updates. Check stale address/firewall cleanup.
- Clean install, repair and uninstall on Windows 10/11; no unrelated adapters/rules removed. Uninstall preserves user maps and retains conflict evidence. In-use owned executables may need reboot deletion; shared driver-store package removal is intentionally separate from deleting our adapter.
- Sign/update normally, interrupt each stage, reject altered/expired/replayed metadata and components, fail the new desktop/launcher/broker, roll back and receive a later corrective sequence.
- Discord absent, unavailable, declined login, changed account, disconnected IPC; public/friends/catalog behavior during community downtime.

## Performance evidence
Record the four-core/eight-thread reference machine and measurement tools. Measure combined application-process resident memory and total CPU with minimized idle, normal UI, thumbnails, map download and active gameplay. Targets: minimized idle <0.5% total CPU; memory <200 MiB before substantial previews; local forwarding overhead <1 ms at p99 excluding internet transit. Record game frame-time distributions with the companion absent, idle, transferring and carrying a session. Bulk updates pause for games/rooms; validate contention under load. Run long sessions and confirm queues/caches/logs/reassembly stay bounded. Microbenchmarks are algorithm checks, not these qualification results.

## Remaining product and operational qualification
On one Windows PC the native desktop imported a Workshop map, hosted a private room and copied an invitation that the standalone guest used to synchronize and reconnect. Windows tests exercised accessible settings controls and offline window recovery. Explorer displayed the four filtered badge states. Its Open and Exit commands restored the window or stopped the fixture as expected. Reopening after a physical monitor change and clean-machine driver and service behavior still need qualification. [Implementation status](../IMPLEMENTATION-STATUS.md) · [Desktop acceptance](ADR-ADOPTION.md)

Validate the exact supported game map slot and Stats API behavior on current game builds. Configure signed driver/source delivery, publisher keys, Authenticode signing and a real update feed. Complete Linux server execution, public TLS/relay/Discord OAuth tests, service load testing and reproducibility review. Review dependency notices and accepted native components before distribution.

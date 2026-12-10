# Browser bridge

Follow the [parent guidance](../AGENTS.md). main.rs composes the local listener and selected profile. HTTP authorization requires the configured loopback host and a paired browser session. fanout.rs owns one native event subscription and the most recent bounded snapshot. Browser events and writes use separate capacity. Pass the assembled WASM package with --assets.

`startup.rs` shares an in-flight explicit Start across tabs. The host finishes startup when a tab disconnects and a later Start can retry a failure. `desktop.rs` contacts the authenticated profile shell and waits for a newly launched shell's readiness marker. Passive status and event reads only attach to the engine.

The fanout waits for a verified first view and releases its native subscription after the last reader leaves. A typed stopped response enables the frontend's Start control. A stream error yields an unavailable event while the listener retries passively.

The HTTP command handler returns typed validation errors for JSON syntax or data errors while retaining their HTTP status. Authentication, media type and body limits are enforced by the transport.

`static_files.rs` serves the selected bundle. An older generated bundle without an entry script uses the ordinary paired entry. Measurement scripts come from development bundles.

Use the [executable contract procedures](../../../docs/BUILDING.md#checkout-local-dev-and-browser-review) to verify the command and the engine result on a fixture profile.

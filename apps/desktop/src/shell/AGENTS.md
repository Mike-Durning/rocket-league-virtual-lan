# Resident desktop shell

Follow the [parent guidance](../AGENTS.md). start.rs acquires the profile-specific activation endpoint and runs the tray event loop. graphics.rs starts and activates a separately disposable WGPU process. Window close, minimize, and explicit quit have distinct lifetimes. Keep the engine and accepted jobs independent of the graphics child.

`--ensure-shell` acknowledges an existing shell without changing window focus. A new owner reads the saved tray/window mode. `--browser-start` also applies that mode to an existing shell when the browser starts a stopped engine.

Run `cargo test -p rl-desktop --lib --locked` for the shared UI. Use the [native and paired browser procedures](../../../../docs/BUILDING.md#checkout-local-dev-and-browser-review) for platform behavior.

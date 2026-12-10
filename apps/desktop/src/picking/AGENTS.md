# Canvas picking verification

Follow the [parent guidance](../AGENTS.md). Exercise the same clipped response bounds and record IDs used by the WebAssembly screen. Test nested controls, scrolling, resizing and reordering against the most recently finished frame.

Popup options on a higher paint layer take priority over controls under the menu. Within a layer the smallest matching target wins.

Run `cargo test -p rl-desktop --lib --locked` for the shared UI. Use the [native and paired browser procedures](../../../../docs/BUILDING.md#checkout-local-dev-and-browser-review) for platform behavior.

# Checkout-local Dev coordinator

Follow the [parent guidance](../AGENTS.md). Watch owns source events and debounce. Generation builds, verifies and copies an immutable runnable set. Session publishes the selected set and owns the preview host. Use a checkout-local profile and complete accepted work before switching binaries.

Run `cargo run -p xtask --locked -- check`. Follow the [build and package procedures](../../../docs/BUILDING.md) for changes to artifact paths or packaging.

The Dev generation requests the development browser bundle so sample views and measurements remain available between rebuilds.

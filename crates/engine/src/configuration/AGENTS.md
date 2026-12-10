# Live configuration

Follow the [parent guidance](../AGENTS.md). Directory notifications invalidate either versioned JSON document, including editor renames. The room actor reconciles both projections, retains last valid values and publishes changes. Watcher callbacks only signal a bounded channel.

Run `cargo test -p rl-engine --locked`. The package and its integration tests should pass.

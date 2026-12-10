# Application entry points

Follow the [workspace guidance](../AGENTS.md). Each package owns the startup and platform wiring of one runnable program. The desktop package also compiles the shared browser UI. The CLI hosts MCP over stdio.

Use the [root task index](../README.md#development-guides) to find the owner. Run `cargo check -p PACKAGE --locked` after changing an entry point. The package should compile and its public command name should still resolve.

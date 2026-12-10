# CLI adapters

Follow the [parent guidance](../AGENTS.md). `main.rs` provides discovery and dispatch. `invoke.rs` validates direct operation arguments before engine access and returns typed errors to stdout with a failing exit code. `mcp.rs` implements the versioned stdio protocol. Invalid tool arguments retain JSON-RPC Invalid Params and include the application error code and retryability in `error.data`. Both paths use EngineProfile and preserve request IDs and job IDs.

Use the [executable contract procedures](../../../docs/BUILDING.md#checkout-local-dev-and-browser-review) to verify the command and the engine result on a fixture profile.

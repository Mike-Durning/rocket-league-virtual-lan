# Job activity and map import review

Follow the [parent guidance](../AGENTS.md). The draft screen renders the staged files, issues and exact revision returned by the engine. Edits and apply share the same typed commands as the CLI and MCP. Keep entity IDs stable across redraws.

Inspecting a completed import job exposes its engine-issued draft. The review action looks up its current revision and hashes through the API before offering apply.

`draft.rs` renders the selected draft. `replies.rs` matches asynchronous results to the requested draft ID and the revision on screen. A conflict on that revision disables edit, apply and discard until the user inspects it again. A completed apply or discard closes its matching review. Newer inspections and edits to another draft can arrive while a job is running.

When the engine reports a changed cache destination, Update preview resubmits the proposed fields even if they were untouched. Apply becomes available after the user receives a current preview. The screen identifies the cached map whose metadata will change.

`history.rs` shows one engine page of retained jobs at a time. Older and Newer follow the engine cursors. Mark read refreshes the requested page, including when an earlier lookup is still in flight.

Run `cargo test -p rl-desktop --lib --locked` for the shared UI. Use the [native and paired browser procedures](../../../../../docs/BUILDING.md#checkout-local-dev-and-browser-review) for platform behavior.

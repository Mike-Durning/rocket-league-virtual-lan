# Browser review surface

Follow the [parent guidance](../AGENTS.md). The Rust egui app paints each screen and reports normalized visible target bounds. JavaScript converts them to viewport CSS coordinates for browser annotation and forwards explicit UI operations to the paired loopback host. Sample mode uses generated display data and cannot send engine commands. Keep pairing tokens and invitation contents out of review metadata.

`review.mjs` starts the shared UI and registers the Codex annotation surface. The release entry pairs to the live engine. The development entry also supports sample views, benchmarks and a latency page that measures trusted navigation input against the rendered destination. Its paired status reads record queue occupancy.

`transport.mjs` forwards typed application errors to the Rust view, including errors returned with HTTP 422 or 429. The view receives the shared error code, message and retryability.

Event-stream capacity errors and disconnects tell the shared UI to wait for updates. The transport retries the event read passively. A stopped event from the paired host allows the sidebar to show Start.

Use the [executable contract procedures](../../../docs/BUILDING.md#checkout-local-dev-and-browser-review) to verify the command and the engine result on a fixture profile.

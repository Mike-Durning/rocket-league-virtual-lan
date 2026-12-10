# Reviewed map imports

Follow the [parent guidance](../AGENTS.md). The draft receipt owns the reviewed revision and the expected destination manifest. Apply verifies the frozen package bytes before taking the cache mutation lock. It commits by rename or guarded manifest update and retains a replayable receipt for seven days. Inspect the map import integration tests when changing the crash/retry protocol.

`MapCache::stage_import` allocates `drafts/<id>/` and saves the review in `draft.json`. It passes `payload` to `MapCache::stage_files`, which copies or extracts the proposed files into `payload/files/`. [Draft layout](stage.rs) · [Copy and extraction](../../cache.rs)

Inspection compares an unapplied draft's recorded destination with the current cached manifest. It reports drift without changing the receipt. The public view derives the reviewed name, author and source from the saved manifest, including for older receipts. Editing with the same proposed fields prepares a new revision against the current destination. A committing receipt keeps its existing recovery path.

Run `cargo test -p rl-maps --locked`. The package and its integration tests should pass.

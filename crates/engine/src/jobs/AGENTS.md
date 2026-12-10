# Durable job queries

Follow the [parent guidance](../AGENTS.md). Notifications use the job database's unread index. Marking a job read changes both the index and the retained job receipt in one transaction. Filters affect the tray count independently of retained job history.

Live completion and interruption recovery use the same eligibility rule. Appearance, placement and engine settings receipts remain in job history.

`history.rs` reads a page of job summaries from the durable time-and-ID index in one read transaction. The continuation points at the first unseen key, including when the job at that key has expired. The notification filter applies only to the tray count.

Run `cargo test -p rl-engine --locked`. The package and its integration tests should pass.

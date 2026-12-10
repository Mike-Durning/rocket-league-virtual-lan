# Guest workflow

Follow the [parent guidance](../AGENTS.md). main.rs owns console input, progress and the process exit status. playtest.rs owns the identity, temporary cache and sequence of visits. visit.rs checks host membership and received files and closes each connection before control returns. Keep invites out of arguments and output.

Run `cargo test -p rl-test-guest --locked`. The fixture host should observe the guest join and rejoin.

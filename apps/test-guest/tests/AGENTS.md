# Standalone guest integration test

Follow the [parent guidance](../AGENTS.md). Exercise the built executable through standard input and watch membership from an independent host. Use temporary map files and local networking. Invitations stay inside the test processes.

Run `cargo test -p rl-test-guest --locked`. The fixture host should observe the guest join and rejoin.

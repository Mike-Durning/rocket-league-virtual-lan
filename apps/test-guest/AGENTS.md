# Standalone test guest

Follow the [parent guidance](../AGENTS.md). This developer executable tests a private room through the public transport and map-cache APIs. Its state belongs to one invocation. Keep it independent of the desktop, installed game, broker, user identity and release payload.

Run `cargo test -p rl-test-guest --locked`. The fixture host should observe the guest join and rejoin.

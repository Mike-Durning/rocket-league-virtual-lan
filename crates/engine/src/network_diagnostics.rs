use crate::runtime::Engine;
use anyhow::{Result, ensure};
impl Engine {
    pub(crate) async fn diagnose_network(&mut self) -> Result<()> {
        ensure!(
            self.session.is_none(),
            "Leave the room before running an independent connectivity check"
        );
        self.discover().await?;
        self.snapshot.status = "Checking UDP endpoint and configured relay…".into();
        self.publish();
        let relay = self.server.as_ref().and_then(|s| s.relay_url.as_deref());
        let endpoint = rl_transport::create_endpoint(rand::random(), relay).await?;
        let reachable = if relay.is_some() {
            tokio::time::timeout(std::time::Duration::from_secs(12), endpoint.online())
                .await
                .is_ok()
        } else {
            false
        };
        let addresses = endpoint.addr().ip_addrs().count();
        endpoint.close().await;
        self.snapshot.status = if relay.is_none() {
            format!(
                "UDP endpoint opened ({addresses} advertised addresses). Choose a community relay for NAT fallback; a second player is needed to verify peer connectivity."
            )
        } else if reachable {
            "UDP endpoint opened and configured relay reached. A second player is still needed to verify the complete peer path.".into()
        } else {
            "UDP endpoint opened, but configured relay could not be reached. Check the community address, certificate and connectivity.".into()
        };
        Ok(())
    }
}

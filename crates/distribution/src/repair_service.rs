use anyhow::Result;
use std::path::{Path, PathBuf};
pub(crate) struct Restart(Option<PathBuf>);
impl Restart {
    pub fn stop(root: &Path) -> Result<Self> {
        Ok(Self(
            rl_platform::stop_service()?.then(|| root.join("rl-broker.exe")),
        ))
    }
}
impl Drop for Restart {
    fn drop(&mut self) {
        if let Some(path) = &self.0
            && let Err(e) = rl_platform::install_service(path)
        {
            tracing::error!(error=%e,"Broker restart after repair failed");
        }
    }
}

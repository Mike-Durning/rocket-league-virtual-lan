use crate::runtime::Engine;
use anyhow::{Result, ensure};
impl Engine {
    pub(crate) async fn select_install(
        &mut self,
        root: String,
        launcher: Option<String>,
    ) -> Result<()> {
        let discovered = self
            .snapshot
            .installs
            .iter()
            .find(|i| i.root == root)
            .cloned();
        let install = if let Some(install) = discovered {
            install
        } else {
            let launcher = launcher.unwrap_or_else(|| "steam".into());
            ensure!(
                launcher == "steam"
                    || launcher.strip_prefix("epic:").is_some_and(|s| !s.is_empty()
                        && s.len() <= 128
                        && s.chars()
                            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')),
                "Choose Steam or a valid Epic application ID"
            );
            tokio::task::spawn_blocking(move || {
                rl_platform::validate_install(std::path::Path::new(&root), &launcher)
            })
            .await??
        };
        self.preferences.selected_game = Some(install.root.clone());
        self.preferences.selected_launcher = Some(install.launcher.clone());
        self.snapshot.selected_install = Some(install);
        self.save()?;
        Ok(())
    }
    pub(crate) async fn restore_selection(&mut self) -> Result<()> {
        if let Some(root) = self.preferences.selected_game.clone() {
            let _ = self
                .select_install(root, self.preferences.selected_launcher.clone())
                .await;
        }
        Ok(())
    }
}

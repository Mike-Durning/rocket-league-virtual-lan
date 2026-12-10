use super::*;
impl Engine {
    pub fn save(&mut self) -> Result<()> {
        let mut next = self.config.engine.value.clone();
        next.preferences = self.preferences.clone();
        let result = self
            .config
            .engine
            .replace(&self.config.engine.revision(), next);
        if result.is_err() {
            self.config.refresh();
        }
        self.reconcile_config();
        result
    }
    pub fn apply_options(&mut self, revision: &str, options: EngineOptions) -> Result<()> {
        let mut next = self.config.engine.value.clone();
        next.options = options;
        self.config.engine.replace(revision, next)?;
        self.reconcile_config();
        Ok(())
    }
    pub fn appearance(
        &mut self,
        revision: &str,
        theme: AppearanceTheme,
        navigation: Vec<String>,
    ) -> Result<()> {
        let mut next = self.config.frontend.value.clone();
        next.theme = theme;
        next.navigation = navigation;
        self.config.frontend.replace(revision, next)?;
        self.reconcile_config();
        Ok(())
    }
    pub fn placement(&mut self, revision: &str, window: Option<WindowPlacement>) -> Result<()> {
        let mut next = self.config.frontend.value.clone();
        next.window = window;
        self.config.frontend.replace(revision, next)?;
        self.reconcile_config();
        Ok(())
    }
    pub fn reconcile_config(&mut self) {
        self.preferences = self.config.prefs();
        self.snapshot.settings = self.config.view();
        self.snapshot.discord_enabled = self.preferences.discord;
        self.server = self.preferences.server_info.clone();
        self.snapshot.server_url = self.preferences.server_url.clone();
        for map in &mut self.snapshot.maps {
            map.favorite = self.preferences.favorites.contains(&map.id);
            map.recent = self.preferences.recent_maps.contains(&map.id);
        }
        self.snapshot.selected_install = self
            .snapshot
            .installs
            .iter()
            .find(|i| Some(&i.root) == self.preferences.selected_game.as_ref())
            .cloned()
            .or_else(|| {
                self.snapshot
                    .selected_install
                    .clone()
                    .filter(|i| Some(&i.root) == self.preferences.selected_game.as_ref())
            })
            .or_else(|| self.snapshot.installs.first().cloned());
    }
}

use crate::runtime::Engine;
use anyhow::{Result, ensure};
use serde_json::{Value, json};
impl Engine {
    pub(crate) async fn apply_import(&mut self, id: String, revision: u64) -> Result<Value> {
        ensure!(
            self.session.is_none(),
            "Leave the room before committing an import"
        );
        let cache = self.cache.clone();
        let map = tokio::task::spawn_blocking(move || cache.apply_draft(&id, revision)).await??;
        self.preferences
            .recent_maps
            .retain(|previous| previous != &map.id);
        self.preferences.recent_maps.insert(0, map.id.clone());
        self.preferences.recent_maps.truncate(32);
        if let Err(error) = self.save() {
            self.snapshot.error = Some(format!(
                "Map imported. Recent-map preferences could not be saved: {error}"
            ));
        }
        self.reload_maps()?;
        self.snapshot.status = "Reviewed map imported and verified".into();
        Ok(json!({"map_id":map.id,"name":map.name}))
    }
}

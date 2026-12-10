use crate::runtime::Engine;
use anyhow::{Result, ensure};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signer, SigningKey};
use rl_protocol::*;
use serde::{Serialize, de::DeserializeOwned};
impl Engine {
    pub async fn select_server(&mut self, raw: String) -> Result<()> {
        let raw = raw.trim().trim_end_matches('/').to_string();
        if raw.is_empty() {
            self.server = None;
            self.preferences.server_info = None;
            self.snapshot.server_url.clear();
            self.preferences.server_url.clear();
            self.save()?;
            return Ok(());
        }
        let url = url::Url::parse(&raw)?;
        ensure!(
            url.scheme() == "https"
                || (url.scheme() == "http"
                    && matches!(url.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"))),
            "Use HTTPS for community servers"
        );
        ensure!(
            url.username().is_empty()
                && url.password().is_none()
                && url.query().is_none()
                && url.fragment().is_none(),
            "Server URL must not contain credentials or query parameters"
        );
        let info: ServerInfo = crate::http::json(
            self.community_client
                .get(format!("{raw}/v1/info"))
                .send()
                .await?,
        )
        .await?;
        ensure!(
            info.version == PROTOCOL_VERSION,
            "Community protocol differs; update app/server"
        );
        if let Some(relay) = &info.relay_url {
            ensure!(
                url::Url::parse(relay)?.scheme() == "https",
                "Community relay must use HTTPS"
            );
        }
        self.preferences.server_info = Some(info.clone());
        self.server = Some(info);
        self.snapshot.server_url = raw.clone();
        self.preferences.server_url = raw;
        self.save()?;
        self.refresh_rooms().await?;
        self.snapshot.status = "Community connected".into();
        Ok(())
    }
    pub async fn signed_post<T: Serialize, R: DeserializeOwned>(
        &self,
        path: &str,
        value: &T,
    ) -> Result<R> {
        ensure!(
            !self.snapshot.server_url.is_empty(),
            "Select a community server first"
        );
        let base = &self.snapshot.server_url;
        let challenge: Challenge = crate::http::json(
            self.community_client
                .get(format!("{base}/v1/challenge/{}", self.snapshot.identity))
                .send()
                .await?,
        )
        .await?;
        let body = serde_json::to_vec(value)?;
        let key = SigningKey::from_bytes(&self.seed);
        let signature = STANDARD.encode(
            key.sign(&auth_payload("POST", path, &challenge.nonce, &body))
                .to_bytes(),
        );
        let response = self
            .community_client
            .post(format!("{base}{path}"))
            .header("x-rl-identity", &self.snapshot.identity)
            .header("x-rl-nonce", challenge.nonce)
            .header("x-rl-signature", signature)
            .header("content-type", "application/json")
            .body(body)
            .send()
            .await?
            .error_for_status()?;
        crate::http::json(response).await
    }
    pub async fn refresh_rooms(&mut self) -> Result<()> {
        ensure!(
            !self.snapshot.server_url.is_empty(),
            "Select a community server first"
        );
        self.snapshot.public_rooms = crate::http::json(
            self.community_client
                .get(format!("{}/v1/rooms", self.snapshot.server_url))
                .send()
                .await?,
        )
        .await?;
        self.snapshot.friends = self
            .signed_post("/v1/friends", &serde_json::json!({}))
            .await?;
        Ok(())
    }
    pub async fn refresh_catalog(&mut self) -> Result<()> {
        self.snapshot.status = "Loading map catalogs…".into();
        self.publish();
        let mut catalog = rl_maps::lethamyr_catalog(&self.client).await?;
        if !self.snapshot.server_url.is_empty() {
            let entries: Vec<CatalogEntry> = crate::http::json(
                self.community_client
                    .get(format!("{}/v1/catalog", self.snapshot.server_url))
                    .send()
                    .await?,
            )
            .await?;
            catalog.extend(entries);
        }
        ensure!(catalog.len() <= 10_000, "Catalog exceeds client limit");
        self.snapshot.catalog = catalog;
        self.snapshot.status = "Catalog loaded".into();
        Ok(())
    }
    pub async fn heartbeat(&self) -> Result<()> {
        let Some(room) = &self.snapshot.room else {
            return Ok(());
        };
        let Some(session) = &self.session else {
            return Ok(());
        };
        let listing = RoomListing {
            id: room.id.clone(),
            owner: self.snapshot.identity.clone(),
            name: room.name.clone(),
            map_name: room
                .map
                .as_ref()
                .map(|m| m.name.clone())
                .unwrap_or_default(),
            players: room.members.len(),
            visibility: RoomVisibility::Public,
            invite: session.invite.clone(),
            updated_at: 0,
        };
        let _: RoomListing = self.signed_post("/v1/rooms", &listing).await?;
        Ok(())
    }
}

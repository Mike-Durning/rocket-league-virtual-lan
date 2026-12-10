use crate::runtime::Engine;
use anyhow::{Result, ensure};
use rl_protocol::*;
use rl_transport::*;
use tokio_util::sync::CancellationToken;
impl Engine {
    pub async fn host(
        &mut self,
        name: String,
        player: String,
        map_id: String,
        settings: GameSettings,
        public: bool,
    ) -> Result<()> {
        ensure!(self.session.is_none(), "Leave your current room first");
        ensure!(
            !name.trim().is_empty()
                && name.len() <= 120
                && !player.trim().is_empty()
                && player.len() <= 64,
            "Enter valid room and player names"
        );
        ensure!(
            !public || self.server.is_some(),
            "Choose a community server before publishing a room"
        );
        let map = self.cache.load(&map_id)?;
        let cache = self.cache.clone();
        let m = map.clone();
        tokio::task::spawn_blocking(move || cache.verify(&m)).await??;
        let relay = self.server.as_ref().and_then(|s| s.relay_url.clone());
        let endpoint = create_endpoint(self.seed, relay.as_deref()).await?;
        for _ in 0..10 {
            if endpoint.addr().ip_addrs().next().is_some() {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
        let state = RoomState {
            id: uuid::Uuid::new_v4().to_string(),
            name,
            host: String::new(),
            members: vec![Member {
                endpoint: String::new(),
                slot: 0,
                name: player,
                ready: false,
            }],
            map: Some(map),
            settings,
            revision: 1,
        };
        let session = host_session(endpoint, self.cache.clone(), state, relay).await?;
        self.snapshot.invite = Some(session.invite.encode()?);
        self.public_host = public;
        self.session = Some(session);
        std::fs::write(self.root.join("session.active"), b"room")?;
        self.snapshot.status = "Room created. Prepare the virtual LAN and map next.".into();
        Ok(())
    }
    pub async fn join(&mut self, value: String, player: String) -> Result<()> {
        ensure!(self.session.is_none(), "Leave your current room first");
        ensure!(
            !player.trim().is_empty() && player.len() <= 64,
            "Enter a valid player name"
        );
        let invite = RoomInvite::decode(&value)?;
        let endpoint = create_endpoint(self.seed, invite.relay_url.as_deref()).await?;
        let session = join_session(endpoint, self.cache.clone(), invite, player).await?;
        self.snapshot.invite = Some(value);
        self.session = Some(session);
        std::fs::write(self.root.join("session.active"), b"room")?;
        self.snapshot.status = "Connecting and synchronizing the map…".into();
        Ok(())
    }
    pub async fn prepare(&mut self) -> Result<()> {
        let root = self.root.clone();
        tokio::task::spawn_blocking(move || rl_platform::check_broker_profile(&root)).await??;
        ensure!(
            !self.snapshot.network_ready,
            "This session is already prepared"
        );
        let room = self
            .snapshot
            .room
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("Wait for room admission"))?;
        let map = room
            .map
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("Room has no map"))?;
        let selected = self
            .snapshot
            .selected_install
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("Select a Rocket League installation"))?;
        let me = room
            .members
            .iter()
            .find(|m| m.endpoint == self.snapshot.identity)
            .ok_or_else(|| anyhow::anyhow!("Missing session membership"))?;
        let request = rl_platform::BrokerRequest::OpenAdapter {
            room_id: room.id.clone(),
            slot: me.slot,
            game_root: selected.root.clone(),
        };
        let response =
            tokio::task::spawn_blocking(move || rl_platform::broker_request(request)).await??;
        let request = rl_platform::BrokerRequest::PrepareMap {
            game_root: selected.root.clone(),
            map_id: map.id.clone(),
        };
        if let Err(e) =
            tokio::task::spawn_blocking(move || rl_platform::broker_request(request)).await?
        {
            let _ = tokio::task::spawn_blocking(|| {
                rl_platform::broker_request(rl_platform::BrokerRequest::CloseAdapter)
            })
            .await;
            return Err(e);
        }
        #[cfg(windows)]
        {
            let mut tap = rl_platform::TapDevice::from_broker(
                response
                    .adapter_handle
                    .ok_or_else(|| anyhow::anyhow!("Broker did not transfer adapter handle"))?,
            )?;
            let session = self.session.as_mut().unwrap();
            let commands = session.commands.clone();
            let (_, dummy) = tokio::sync::mpsc::channel(1);
            let mut incoming = std::mem::replace(&mut session.frames, dummy);
            let stop = CancellationToken::new();
            let cancel = stop.clone();
            tokio::spawn(async move {
                loop {
                    tokio::select! {_=cancel.cancelled()=>break,Some(frame)=incoming.recv()=>{tap.write_frame(&frame);},Some(frame)=tap.frames.recv()=>{let _=commands.try_send(SessionCommand::Frame(bytes::Bytes::from(frame)));}}
                }
            });
            self.bridge = Some(stop);
        }
        self.snapshot.network_ready = true;
        self.snapshot.map_ready = true;
        self.snapshot.broker_available = true;
        self.snapshot.driver_available = response.driver_available;
        self.snapshot.status =
            "Prepared. Launch Rocket League, then follow the native LAN steps.".into();
        Ok(())
    }
    pub async fn leave(&mut self) -> Result<()> {
        self.public_host = false;
        let prepared = self.snapshot.network_ready;
        if let Some(cancel) = self.bridge.take() {
            cancel.cancel();
        }
        if let Some(session) = self.session.take() {
            session.cancel.cancel();
        }
        let _ = std::fs::remove_file(self.root.join("session.active"));
        if prepared {
            let _ = tokio::task::spawn_blocking(|| {
                rl_platform::broker_request(rl_platform::BrokerRequest::CloseAdapter)
            })
            .await;
        }
        self.snapshot.room = None;
        self.snapshot.invite = None;
        self.snapshot.network_ready = false;
        self.snapshot.map_ready = false;
        self.snapshot.match_observed = false;
        self.snapshot.transfer_progress = None;
        self.snapshot.status =
            "Disconnected. Close Rocket League to finish restoring game files.".into();
        self.update_presence().await?;
        Ok(())
    }
    pub async fn event(&mut self, event: SessionEvent) {
        match event {
            SessionEvent::State(state) => {
                self.snapshot.room = Some(state);
                let _ = self.update_presence().await;
            }
            SessionEvent::MapReady(_) => {
                let _ = self.reload_maps();
                self.snapshot.transfer_progress = None;
                self.snapshot.status =
                    "Map synchronized and verified. Prepare the session next.".into();
            }
            SessionEvent::Progress(p) => self.snapshot.transfer_progress = Some(p),
            SessionEvent::Stats(s) => self.snapshot.network = s,
            SessionEvent::Error(e) => self.snapshot.error = Some(e),
            SessionEvent::Closed(reason) => {
                let _ = self.leave().await;
                self.snapshot.status = reason;
            }
            SessionEvent::Frame(_) => {}
        }
    }
}

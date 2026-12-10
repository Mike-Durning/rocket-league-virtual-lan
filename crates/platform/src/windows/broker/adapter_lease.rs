use super::*;
impl Broker {
    pub(super) fn open_adapter(
        &mut self,
        pid: u32,
        room_id: String,
        slot: u8,
        game_root: String,
        response: &mut BrokerResponse,
    ) -> Result<()> {
        ensure!(self.lease.is_none(), "Adapter already active");
        network_recovery::recover(&self.config)?;
        let result = self.activate_adapter(pid, room_id, slot, game_root, response);
        if result.is_err() {
            let _ = network_recovery::recover(&self.config);
        }
        result
    }
    fn activate_adapter(
        &mut self,
        pid: u32,
        room_id: String,
        slot: u8,
        game_root: String,
        response: &mut BrokerResponse,
    ) -> Result<()> {
        ensure!(self.lease.is_none(), "Adapter already active");
        ensure!(
            slot < 8 && uuid::Uuid::parse_str(&room_id).is_ok(),
            "Invalid session address"
        );
        let game = crate::validate_install(Path::new(&game_root), "steam")?;
        let octet = virtual_octet(&room_id);
        let device = format!(r"\\.\Global\{}.tap", self.config.adapter_guid);
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .share_mode(3)
            .custom_flags(0x40000000)
            .open(device)?;
        network_recovery::record(&self.config, octet, slot)?;
        set_media(file.as_raw_handle(), true)?;
        if let Err(e) = super::super::ip::configure(&self.config.adapter_guid, octet, slot) {
            let _ = set_media(file.as_raw_handle(), false);
            return Err(e);
        }
        if let Err(e) = super::super::firewall::allow_game(
            &Path::new(&game.root).join("Binaries/Win64/RocketLeague.exe"),
            octet,
        ) {
            let _ = super::super::ip::clear(&self.config.adapter_guid, octet, slot);
            let _ = set_media(file.as_raw_handle(), false);
            return Err(e);
        }
        // SAFETY: Transfer only the TAP handle into the authenticated client's process.
        unsafe {
            let process = OpenProcess(0x40 | 0x1000, 0, pid);
            ensure!(!process.is_null(), "Cannot open engine for handle transfer");
            let process = OwnedHandle::from_raw_handle(process);
            let mut duplicated = ptr::null_mut();
            ensure!(
                DuplicateHandle(
                    GetCurrentProcess(),
                    file.as_raw_handle(),
                    process.as_raw_handle(),
                    &mut duplicated,
                    0,
                    0,
                    2
                ) != 0,
                "Adapter handle transfer failed"
            );
            response.adapter_handle = Some(duplicated as u64);
            self.lease = Some(Lease {
                pid,
                octet,
                slot,
                process,
                adapter: file.into(),
            });
        }
        response.adapter_guid = Some(self.config.adapter_guid.clone());
        response.message = "Virtual LAN active".into();
        Ok(())
    }
}

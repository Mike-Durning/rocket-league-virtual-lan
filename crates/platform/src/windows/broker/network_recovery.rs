use super::*;
#[derive(serde::Serialize, serde::Deserialize)]
struct AddressLease {
    guid: String,
    octet: u8,
    slot: u8,
}
pub(super) fn record(config: &BrokerConfig, octet: u8, slot: u8) -> Result<()> {
    rl_maps::atomic_json(
        &machine_root().join("network-lease.json"),
        &AddressLease {
            guid: config.adapter_guid.clone(),
            octet,
            slot,
        },
    )
}
pub(super) fn recover(config: &BrokerConfig) -> Result<()> {
    let journal = machine_root().join("network-lease.json");
    if !journal.exists() {
        return Ok(());
    }
    let lease: AddressLease = serde_json::from_reader(fs::File::open(&journal)?)?;
    ensure!(
        lease.guid == config.adapter_guid && lease.slot < 8,
        "Network recovery journal does not match the installed adapter"
    );
    super::super::ip::clear(&lease.guid, lease.octet, lease.slot)?;
    super::super::firewall::clear()?;
    if let Ok(device) = OpenOptions::new()
        .read(true)
        .write(true)
        .share_mode(3)
        .open(format!(r"\\.\Global\{}.tap", lease.guid))
    {
        set_media(device.as_raw_handle(), false)?;
    }
    fs::remove_file(journal)?;
    Ok(())
}
pub(super) fn forget() -> Result<()> {
    match fs::remove_file(machine_root().join("network-lease.json")) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.into()),
    }
}

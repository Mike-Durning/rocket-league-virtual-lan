use super::{native::wide, registry};
use anyhow::{Result, ensure};
use std::path::Path;
use windows::{
    Win32::{
        Devices::DeviceAndDriverInstallation::*,
        Storage::FileSystem::{MOVEFILE_DELAY_UNTIL_REBOOT, MoveFileExW},
    },
    core::PCWSTR,
};
pub fn delete_after_reboot(path: &Path) -> Result<()> {
    let name = wide(&path.to_string_lossy());
    // SAFETY: Setup schedules only an owned installation path, never a user supplied deletion target.
    unsafe {
        MoveFileExW(PCWSTR(name.as_ptr()), None, MOVEFILE_DELAY_UNTIL_REBOOT)?;
    }
    Ok(())
}
pub fn remove_companion_adapter() -> Result<()> {
    let file = crate::machine_root().join("broker.json");
    if !file.exists() {
        return Ok(());
    }
    let config: crate::BrokerConfig = serde_json::from_reader(std::fs::File::open(file)?)?;
    let class = windows::core::GUID::from_u128(0x4d36e972_e325_11ce_bfc1_08002be10318);
    // SAFETY: Enumerate network devices; remove only the driver key matching the protected app configuration.
    unsafe {
        let devices = SetupDiGetClassDevsW(Some(&class), None, None, DIGCF_PRESENT)?;
        let result = (|| -> Result<()> {
            for index in 0..4096 {
                let mut data = SP_DEVINFO_DATA {
                    cbSize: std::mem::size_of::<SP_DEVINFO_DATA>() as u32,
                    ..Default::default()
                };
                if SetupDiEnumDeviceInfo(devices, index, &mut data).is_err() {
                    break;
                }
                let mut buffer = [0u8; 1024];
                if SetupDiGetDeviceRegistryPropertyW(
                    devices,
                    &data,
                    SPDRP_DRIVER,
                    None,
                    Some(&mut buffer),
                    None,
                )
                .is_err()
                {
                    continue;
                }
                let text: Vec<u16> = buffer
                    .chunks_exact(2)
                    .map(|b| u16::from_le_bytes([b[0], b[1]]))
                    .take_while(|v| *v != 0)
                    .collect();
                let key = String::from_utf16(&text)?;
                let path = format!(r"SYSTEM\CurrentControlSet\Control\Class\{key}");
                let id = registry::read_machine_string(&path, "NetCfgInstanceId")?;
                if id.as_deref() == Some(config.adapter_guid.as_str()) {
                    ensure!(
                        registry::read_machine_string(&path, "ComponentId")?.as_deref()
                            == Some("tap0901"),
                        "Refusing removal of an unrelated network device"
                    );
                    SetupDiCallClassInstaller(DIF_REMOVE, devices, Some(&data))?;
                    break;
                }
            }
            Ok(())
        })();
        let _ = SetupDiDestroyDeviceInfoList(devices);
        result?;
    }
    super::firewall::clear()?;
    Ok(())
}

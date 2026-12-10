use super::{native::wide, registry};
use anyhow::{Result, ensure};
use std::path::Path;
use windows::{Win32::Devices::DeviceAndDriverInstallation::*, core::PCWSTR};
const CLASS: &str =
    r"SYSTEM\CurrentControlSet\Control\Class\{4D36E972-E325-11CE-BFC1-08002BE10318}";
pub fn all_tap_adapters() -> Result<Vec<String>> {
    let mut out = vec![];
    for key in registry::adapter_keys()? {
        let path = format!("{CLASS}\\{key}");
        if registry::read_machine_string(&path, "ComponentId")?
            .is_some_and(|s| s.eq_ignore_ascii_case("tap0901"))
            && let Some(id) = registry::read_machine_string(&path, "NetCfgInstanceId")?
        {
            out.push(id);
        }
    }
    Ok(out)
}
pub fn find_adapter() -> Result<Option<String>> {
    let config = crate::machine_root().join("broker.json");
    if config.exists() {
        let c: crate::BrokerConfig = serde_json::from_reader(std::fs::File::open(config)?)?;
        if all_tap_adapters()?.contains(&c.adapter_guid) {
            return Ok(Some(c.adapter_guid));
        }
    }
    Ok(None)
}
pub fn install_driver(inf: &Path) -> Result<String> {
    ensure!(
        inf.is_file()
            && inf
                .extension()
                .is_some_and(|s| s.eq_ignore_ascii_case("inf")),
        "A signed TAP driver INF package is required"
    );
    let before = all_tap_adapters()?;
    let path = wide(&inf.canonicalize()?.to_string_lossy());
    let mut class = windows::core::GUID::zeroed();
    let mut class_name = [0u16; 256];
    // SAFETY: SetupAPI validates the signed driver package. Device handles and buffers are owned here.
    unsafe {
        SetupDiGetINFClassW(PCWSTR(path.as_ptr()), &mut class, &mut class_name, None)?;
        let set = SetupDiCreateDeviceInfoList(Some(&class), None)?;
        let result = (|| -> Result<()> {
            let mut info = SP_DEVINFO_DATA {
                cbSize: std::mem::size_of::<SP_DEVINFO_DATA>() as u32,
                ..Default::default()
            };
            SetupDiCreateDeviceInfoW(
                set,
                PCWSTR(class_name.as_ptr()),
                &class,
                None,
                None,
                DICD_GENERATE_ID,
                Some(&mut info),
            )?;
            let id: Vec<u8> = "tap0901\0\0"
                .encode_utf16()
                .flat_map(u16::to_le_bytes)
                .collect();
            SetupDiSetDeviceRegistryPropertyW(set, &mut info, SPDRP_HARDWAREID, Some(&id))?;
            SetupDiCallClassInstaller(DIF_REGISTERDEVICE, set, Some(&info))?;
            let mut reboot = windows::core::BOOL::default();
            let mut params = SP_DEVINSTALL_PARAMS_W {
                cbSize: std::mem::size_of::<SP_DEVINSTALL_PARAMS_W>() as u32,
                Flags: DI_ENUMSINGLEINF,
                ..Default::default()
            };
            ensure!(
                path.len() <= params.DriverPath.len(),
                "Driver INF path exceeds SetupAPI limit"
            );
            params.DriverPath[..path.len()].copy_from_slice(&path);
            SetupDiSetDeviceInstallParamsW(set, Some(&info), &params)?;
            SetupDiBuildDriverInfoList(set, Some(&mut info), SPDIT_COMPATDRIVER)?;
            let mut driver = SP_DRVINFO_DATA_V2_W {
                cbSize: std::mem::size_of::<SP_DRVINFO_DATA_V2_W>() as u32,
                ..Default::default()
            };
            SetupDiEnumDriverInfoW(set, Some(&info), SPDIT_COMPATDRIVER, 0, &mut driver)?;
            let install = DiInstallDevice(
                None,
                set,
                &info,
                Some(&driver),
                DIIDFLAG_NOFINISHINSTALLUI,
                Some(&mut reboot),
            );
            let _ = SetupDiDestroyDriverInfoList(set, Some(&info), SPDIT_COMPATDRIVER);
            if let Err(e) = install {
                let _ = SetupDiCallClassInstaller(DIF_REMOVE, set, Some(&info));
                return Err(e.into());
            }
            Ok(())
        })();
        let _ = SetupDiDestroyDeviceInfoList(set);
        result?;
    }
    for _ in 0..20 {
        if let Some(id) = all_tap_adapters()?
            .into_iter()
            .find(|i| !before.contains(i))
        {
            return Ok(id);
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    anyhow::bail!("Driver installed but adapter is not ready; restart Windows and run repair")
}

use super::native::wide;
use anyhow::Result;
use windows::{Win32::System::Registry::*, core::PCWSTR};
pub fn read_user_string(path: &str, name: &str) -> Result<Option<String>> {
    read_string(HKEY_CURRENT_USER, path, name)
}
pub fn read_machine_string(path: &str, name: &str) -> Result<Option<String>> {
    read_string(HKEY_LOCAL_MACHINE, path, name)
}
fn read_string(root: HKEY, path: &str, name: &str) -> Result<Option<String>> {
    let mut key = HKEY::default();
    // SAFETY: Names are nul-terminated; opened key is closed after bounded queries.
    unsafe {
        if RegOpenKeyExW(root, PCWSTR(wide(path).as_ptr()), None, KEY_READ, &mut key).is_err() {
            return Ok(None);
        }
        let mut len = 0;
        let n = wide(name);
        let _ = RegQueryValueExW(key, PCWSTR(n.as_ptr()), None, None, None, Some(&mut len));
        if len > 64 * 1024 {
            let _ = RegCloseKey(key);
            anyhow::bail!("Registry value too large");
        }
        let mut buffer = vec![0u8; len as usize];
        let result = RegQueryValueExW(
            key,
            PCWSTR(n.as_ptr()),
            None,
            None,
            Some(buffer.as_mut_ptr()),
            Some(&mut len),
        );
        let _ = RegCloseKey(key);
        if result.is_err() {
            return Ok(None);
        }
        let units: Vec<_> = buffer
            .chunks_exact(2)
            .map(|b| u16::from_le_bytes([b[0], b[1]]))
            .take_while(|u| *u != 0)
            .collect();
        Ok(Some(String::from_utf16_lossy(&units)))
    }
}
pub fn adapter_keys() -> Result<Vec<String>> {
    let path =
        wide(r"SYSTEM\CurrentControlSet\Control\Class\{4D36E972-E325-11CE-BFC1-08002BE10318}");
    let mut key = HKEY::default();
    let mut out = vec![];
    // SAFETY: Enumeration uses a fixed bounded buffer and closes the key on exit.
    unsafe {
        RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(path.as_ptr()),
            None,
            KEY_READ,
            &mut key,
        )
        .ok()?;
        for index in 0..4096 {
            let mut buffer = [0u16; 256];
            let mut len = 256;
            let result = RegEnumKeyExW(
                key,
                index,
                Some(windows::core::PWSTR(buffer.as_mut_ptr())),
                &mut len,
                None,
                None,
                None,
                None,
            );
            if result.is_err() {
                break;
            }
            out.push(String::from_utf16_lossy(&buffer[..len as usize]));
        }
        RegCloseKey(key).ok()?;
    }
    Ok(out)
}

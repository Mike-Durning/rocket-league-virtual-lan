use super::native::wide;
use anyhow::{Result, ensure};
use std::path::Path;
use windows::{
    Win32::{
        System::Registry::*,
        UI::{
            Shell::ShellExecuteW,
            WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW, SW_HIDE},
        },
    },
    core::PCWSTR,
};
pub fn show_error(message: &str) {
    // SAFETY: Nul-terminated application-owned strings; no window ownership is transferred.
    unsafe {
        MessageBoxW(
            None,
            PCWSTR(wide(message).as_ptr()),
            PCWSTR(wide("RL LAN Companion").as_ptr()),
            MB_OK | MB_ICONERROR,
        );
    }
}
pub fn open_web_url(url: &str) -> Result<()> {
    ensure!(
        url.starts_with("https://discord.com/oauth2/authorize?")
            || url.starts_with("https://lethamyr.com/"),
        "Unsupported external destination"
    );
    // SAFETY: Only explicitly allowlisted HTTPS destinations are opened.
    unsafe {
        let r = ShellExecuteW(
            None,
            PCWSTR(wide("open").as_ptr()),
            PCWSTR(wide(url).as_ptr()),
            None,
            None,
            windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL,
        );
        ensure!(r.0 as isize > 32, "Browser launch failed");
    }
    Ok(())
}
pub fn elevate_setup(exe: &Path, args: &str) -> Result<()> {
    // SAFETY: Caller supplies this application's own setup executable and internally escaped arguments.
    unsafe {
        let r = ShellExecuteW(
            None,
            PCWSTR(wide("runas").as_ptr()),
            PCWSTR(wide(&exe.to_string_lossy()).as_ptr()),
            PCWSTR(wide(args).as_ptr()),
            None,
            SW_HIDE,
        );
        ensure!(r.0 as isize > 32, "Setup elevation was cancelled or failed");
    }
    Ok(())
}
pub fn register_application(root: &Path) -> Result<()> {
    super::shortcut::install(root)?;
    let launcher = root.join("rl-launcher.exe");
    let setup = root.join("rl-setup.exe");
    set_string(r"Software\Classes\rllan", "", "URL:RL LAN Companion")?;
    set_string(r"Software\Classes\rllan", "URL Protocol", "")?;
    set_string(
        r"Software\Classes\rllan\shell\open\command",
        "",
        &format!("\"{}\" --invite \"%1\"", launcher.display()),
    )?;
    let uninstall = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\RLLanCompanion";
    set_string(uninstall, "DisplayName", "RL LAN Companion")?;
    set_string(uninstall, "DisplayVersion", env!("CARGO_PKG_VERSION"))?;
    set_string(uninstall, "Publisher", "RL LAN Companion contributors")?;
    set_string(uninstall, "InstallLocation", &root.to_string_lossy())?;
    set_string(
        uninstall,
        "UninstallString",
        &format!("\"{}\" --uninstall", setup.display()),
    )?;
    Ok(())
}
fn set_string(path: &str, name: &str, value: &str) -> Result<()> {
    let mut key = HKEY::default();
    let data: Vec<u8> = wide(value).iter().flat_map(|v| v.to_le_bytes()).collect();
    // SAFETY: Bounded UTF-16 registry strings are written only beneath this app's fixed keys.
    unsafe {
        RegCreateKeyExW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(wide(path).as_ptr()),
            None,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut key,
            None,
        )
        .ok()?;
        let r = RegSetValueExW(key, PCWSTR(wide(name).as_ptr()), None, REG_SZ, Some(&data));
        let _ = RegCloseKey(key);
        r.ok()?;
    }
    Ok(())
}
pub fn unregister_application() -> Result<()> {
    super::shortcut::remove()?;
    // SAFETY: Fixed app-owned registration keys only; no caller-controlled recursive target.
    unsafe {
        let _ = RegDeleteTreeW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(wide(r"Software\Classes\rllan").as_ptr()),
        );
        let _ = RegDeleteTreeW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(
                wide(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\RLLanCompanion")
                    .as_ptr(),
            ),
        );
    }
    Ok(())
}

use super::native::wide;
use anyhow::{Result, ensure};
use rl_protocol::GameInstall;
use windows::{
    Win32::{
        Foundation::CloseHandle, System::Diagnostics::ToolHelp::*, UI::Shell::ShellExecuteW,
        UI::WindowsAndMessaging::SW_SHOWNORMAL,
    },
    core::PCWSTR,
};
pub fn launch_game(install: &GameInstall) -> Result<()> {
    let target = if install.launcher == "steam" {
        "steam://rungameid/252950".to_string()
    } else if let Some(app) = install.launcher.strip_prefix("epic:") {
        ensure!(
            app.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'),
            "Invalid Epic application ID"
        );
        format!("com.epicgames.launcher://apps/{app}?action=launch&silent=true")
    } else {
        anyhow::bail!("Select Steam or Epic as the launcher");
    };
    // SAFETY: ShellExecute only receives a constructed launcher URI, never peer-supplied commands.
    unsafe {
        let result = ShellExecuteW(
            None,
            PCWSTR(wide("open").as_ptr()),
            PCWSTR(wide(&target).as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        );
        ensure!(
            result.0 as isize > 32,
            "Launcher did not accept the request"
        );
    }
    Ok(())
}
pub fn engine_running() -> bool {
    running_executable("rl-engine.exe")
}
pub fn game_running() -> bool {
    running_executable("RocketLeague.exe")
}
fn running_executable(executable: &str) -> bool {
    // SAFETY: Snapshot and PROCESSENTRY32W have correct sizes and bounded UTF-16 decoding.
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return false;
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut found = false;
        if Process32FirstW(snapshot, &mut entry).is_ok() {
            loop {
                let n = entry
                    .szExeFile
                    .iter()
                    .position(|u| *u == 0)
                    .unwrap_or(entry.szExeFile.len());
                if String::from_utf16_lossy(&entry.szExeFile[..n]).eq_ignore_ascii_case(executable)
                {
                    found = true;
                    break;
                }
                if Process32NextW(snapshot, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snapshot);
        found
    }
}

use super::native::wide;
use anyhow::Result;
use std::path::{Path, PathBuf};
use windows::{
    Win32::{System::Com::*, UI::Shell::*},
    core::{Interface, PCWSTR},
};
fn path() -> Result<PathBuf> {
    // SAFETY: Known-folder allocation is owned by this call and released after converting the string.
    unsafe {
        let value = SHGetKnownFolderPath(&FOLDERID_CommonPrograms, KF_FLAG_DEFAULT, None)?;
        let text = value.to_string();
        CoTaskMemFree(Some(value.0.cast()));
        Ok(PathBuf::from(text?).join("RL LAN Companion.lnk"))
    }
}
pub(super) fn install(root: &Path) -> Result<()> {
    // SAFETY: Initialize COM for this setup thread; all interfaces drop before uninitialization.
    unsafe {
        let initialized = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let result = (|| -> Result<()> {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            link.SetPath(PCWSTR(
                wide(&root.join("rl-launcher.exe").to_string_lossy()).as_ptr(),
            ))?;
            link.SetWorkingDirectory(PCWSTR(wide(&root.to_string_lossy()).as_ptr()))?;
            link.SetDescription(PCWSTR(
                wide("Play Rocket League custom maps with your community").as_ptr(),
            ))?;
            let file: IPersistFile = link.cast()?;
            file.Save(PCWSTR(wide(&path()?.to_string_lossy()).as_ptr()), true)?;
            Ok(())
        })();
        if initialized {
            CoUninitialize();
        }
        result
    }
}
pub(super) fn remove() -> Result<()> {
    match std::fs::remove_file(path()?) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.into()),
    }
}

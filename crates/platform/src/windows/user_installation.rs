use anyhow::{Context, Result, ensure};
use std::path::{Path, PathBuf};
use windows::{
    Win32::System::ApplicationInstallationAndServicing::*,
    core::{PCWSTR, PWSTR, w},
};

/// Match this executable's directory to current-user Windows Installer registration.
/// The inexpensive hint avoids an MSI inventory walk for checkout and protected workers.
pub fn installed_client(directory: &Path) -> Result<Option<PathBuf>> {
    let Some(root) = registered_client()? else {
        return Ok(None);
    };
    Ok((root == directory.canonicalize()?).then_some(root))
}

/// The registry value is only a hint. Use Windows Installer's current-user
/// unmanaged registration for the production upgrade family as the authority.
pub fn registered_client() -> Result<Option<PathBuf>> {
    let Some(hint) =
        super::registry::read_user_string(r"Software\RLLanCompanion\Installer", "ClientPath")?
    else {
        return Ok(None);
    };
    let Ok(actual) = Path::new(&hint).canonicalize() else {
        return Ok(None);
    };
    for index in 0..256 {
        let mut product = [0u16; 39];
        // SAFETY: A Windows product code is exactly 38 UTF-16 units plus its terminator.
        let code = unsafe {
            MsiEnumRelatedProductsW(
                w!("{02B7BEB7-E6E5-4C9F-90DF-731005243B1B}"),
                None,
                index,
                PWSTR(product.as_mut_ptr()),
            )
        };
        if code == 259 {
            return Ok(None);
        }
        ensure!(code == 0, "Windows Installer enumeration failed ({code})");
        let mut path = vec![0u16; 32768];
        let mut size = path.len() as u32;
        // SAFETY: Only the current user's unmanaged registration is queried. The path buffer is bounded.
        let status = unsafe {
            MsiGetProductInfoExW(
                PCWSTR(product.as_ptr()),
                PCWSTR::null(),
                MSIINSTALLCONTEXT_USERUNMANAGED,
                w!("InstallLocation"),
                Some(PWSTR(path.as_mut_ptr())),
                Some(&mut size),
            )
        };
        if status == 1605 {
            continue;
        }
        ensure!(
            status == 0 && (size as usize) < path.len(),
            "Windows Installer location lookup failed ({status})"
        );
        let root = PathBuf::from(String::from_utf16(&path[..size as usize])?);
        if root.canonicalize().ok().as_ref() == Some(&actual) {
            return Ok(Some(actual));
        }
    }
    anyhow::bail!("Unexpected number of companion registrations")
}

pub fn protected_client_directory(directory: &Path) -> Result<Option<PathBuf>> {
    let root = crate::installed_root();
    let versioned = is_protected_generation(directory, &root)?;
    if !versioned && installed_client(directory)?.is_none() {
        return Ok(None);
    }
    let activation = root.join("active.json");
    if !activation.try_exists()? {
        ensure!(!versioned, "Protected installation has no active release");
        return Ok(None);
    }
    let state: rl_protocol::ActivationState =
        serde_json::from_reader(std::fs::File::open(activation)?)?;
    ensure!(
        state.active.len() <= 40
            && state.active.split('.').count() == 3
            && state
                .active
                .split('.')
                .all(|part| !part.is_empty() && part.bytes().all(|c| c.is_ascii_digit())),
        "Invalid protected game integration version"
    );
    let runtime = root.join("versions").join(state.active);
    rl_maps::reject_reparse(&runtime)?;
    let exe = runtime.join("rl-engine.exe");
    ensure!(exe.is_file(), "Protected game integration needs repair");
    let location = runtime
        .canonicalize()
        .context("Cannot open the protected game integration directory")?;
    ensure!(
        location.starts_with(root.canonicalize()?.join("versions")),
        "Unexpected game integration location"
    );
    Ok(Some(location))
}

fn is_protected_generation(directory: &Path, root: &Path) -> Result<bool> {
    let Some(parent) = directory.parent() else {
        return Ok(false);
    };
    if !parent
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.eq_ignore_ascii_case("versions"))
    {
        return Ok(false);
    }
    let versions = root.join("versions");
    Ok(versions.try_exists()? && parent.canonicalize()? == versions.canonicalize()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_direct_generations_of_the_selected_installation_follow_activation() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("installed");
        let old = root.join("versions/1.0.0");
        let dev = dir.path().join("checkout/versions/1.0.0");
        std::fs::create_dir_all(old.join("nested")).unwrap();
        std::fs::create_dir_all(&dev).unwrap();
        assert!(is_protected_generation(&old, &root).unwrap());
        assert!(!is_protected_generation(&dev, &root).unwrap());
        assert!(!is_protected_generation(&old.join("nested"), &root).unwrap());
    }
}

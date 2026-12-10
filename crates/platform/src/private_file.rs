use anyhow::Result;
use std::{fs::File, io::Write, path::Path};

/// Create a new secret file with account-only access before writing its first byte.
fn create_private_file(path: &Path) -> Result<File> {
    rl_maps::reject_reparse(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        Ok(File::options()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(path)?)
    }
    #[cfg(windows)]
    {
        use crate::windows::{current_sid, native::*};
        use std::os::windows::{ffi::OsStrExt, io::FromRawHandle};
        use windows::{
            Win32::{
                Foundation::GENERIC_WRITE,
                Security::SECURITY_ATTRIBUTES,
                Storage::FileSystem::{
                    CREATE_NEW, CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_NONE,
                },
            },
            core::PCWSTR,
        };
        let acl = wide(&format!("D:P(A;;FA;;;SY)(A;;FA;;;{})", current_sid()?));
        let mut descriptor = std::ptr::null_mut();
        let name: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        // SAFETY: Windows allocates a descriptor, copies it on creation, then returns an owned file handle.
        unsafe {
            anyhow::ensure!(
                ConvertStringSecurityDescriptorToSecurityDescriptorW(
                    acl.as_ptr(),
                    1,
                    &mut descriptor,
                    std::ptr::null_mut()
                ) != 0,
                "Invalid private file ACL"
            );
            let attributes = SECURITY_ATTRIBUTES {
                nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
                lpSecurityDescriptor: descriptor,
                bInheritHandle: false.into(),
            };
            let handle = CreateFileW(
                PCWSTR(name.as_ptr()),
                GENERIC_WRITE.0,
                FILE_SHARE_NONE,
                Some(&attributes),
                CREATE_NEW,
                FILE_ATTRIBUTE_NORMAL,
                None,
            );
            LocalFree(descriptor);
            Ok(File::from_raw_handle(handle?.0))
        }
    }
}

/// Publish complete bytes without replacing an existing secret or exposing a partial descriptor.
pub fn write_private_file(path: &Path, bytes: &[u8]) -> Result<()> {
    let directory = path
        .parent()
        .ok_or_else(|| anyhow::anyhow!("Secret needs a parent directory"))?;
    let scratch = directory.join(format!(".private-{}.tmp", uuid::Uuid::new_v4()));
    let mut file = create_private_file(&scratch)?;
    let temp = tempfile::TempPath::try_from_path(scratch)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    temp.persist_noclobber(path)
        .map_err(|failure| failure.error)?;
    Ok(())
}

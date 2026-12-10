use super::{native::*, security::current_sid};
use anyhow::{Result, ensure};
use std::{os::windows::io::AsRawHandle, path::Path, ptr};
use tokio::net::windows::named_pipe::{
    ClientOptions, NamedPipeClient, NamedPipeServer, ServerOptions,
};

pub(crate) fn endpoint(key: &str) -> Result<String> {
    Ok(format!(
        r"\\.\pipe\RLLanCompanion.Engine.{}.{}",
        current_sid()?,
        key
    ))
}

/// Windows checks the caller's SID before any application message can be read.
/// This channel has no broker authority and accepts local connections only.
pub fn engine_listener(name: &str, first: bool) -> Result<NamedPipeServer> {
    let sddl = wide(&format!("D:P(A;;GA;;;{})", current_sid()?));
    let mut desc = ptr::null_mut();
    // SAFETY: sddl is a terminated string and Windows returns a LocalAlloc descriptor.
    unsafe {
        ensure!(
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                sddl.as_ptr(),
                1,
                &mut desc,
                ptr::null_mut()
            ) != 0,
            "Cannot create user-only engine ACL"
        );
    }
    let mut attrs = SecurityAttributes {
        length: size_of::<SecurityAttributes>() as u32,
        descriptor: desc,
        inherit: 0,
    };
    // SAFETY: CreateNamedPipe copies the descriptor before returning; attrs lives through that call.
    let server = unsafe {
        let result = ServerOptions::new()
            .first_pipe_instance(first)
            .reject_remote_clients(true)
            .create_with_security_attributes_raw(
                name,
                (&mut attrs as *mut SecurityAttributes).cast(),
            );
        LocalFree(desc);
        result
    };
    Ok(server?)
}

pub(crate) fn connect(name: &str, engine_image: &Path) -> Result<NamedPipeClient> {
    let stream = ClientOptions::new()
        .security_qos_flags(0x10000)
        .open(name)?;
    let mut pid = 0;
    // SAFETY: The client owns this connected pipe throughout the process query.
    unsafe {
        ensure!(
            GetNamedPipeServerProcessId(stream.as_raw_handle(), &mut pid) != 0,
            "Cannot identify the profile engine"
        );
    }
    verify_image(pid, engine_image)?;
    Ok(stream)
}

pub fn is_graphics_client(stream: &NamedPipeServer, expected: &Path) -> bool {
    let mut pid = 0;
    // SAFETY: The server side of this accepted connection is still open.
    unsafe {
        GetNamedPipeClientProcessId(stream.as_raw_handle(), &mut pid) != 0
            && verify_image(pid, expected).is_ok()
    }
}

pub(super) fn verify_image(pid: u32, expected: &Path) -> Result<()> {
    use std::os::windows::io::{FromRawHandle, OwnedHandle};
    let mut path = vec![0u16; 32768];
    let mut length = path.len() as u32;
    // SAFETY: The connected pipe remains open. The owned process handle pins the
    // queried process while its executable path and account SID are checked.
    unsafe {
        let process = OpenProcess(0x1000, 0, pid);
        ensure!(!process.is_null(), "Cannot inspect the profile engine");
        let process = OwnedHandle::from_raw_handle(process);
        ensure!(
            super::security::process_sid(process.as_raw_handle())? == current_sid()?,
            "Engine account mismatch"
        );
        ensure!(
            QueryFullProcessImageNameW(process.as_raw_handle(), 0, path.as_mut_ptr(), &mut length)
                != 0,
            "Cannot identify engine binary"
        );
    }
    let image =
        std::path::PathBuf::from(String::from_utf16(&path[..length as usize])?).canonicalize()?;
    ensure!(
        image == expected.canonicalize()?,
        "The profile engine belongs to a different build. Stop it from that build before switching."
    );
    Ok(())
}

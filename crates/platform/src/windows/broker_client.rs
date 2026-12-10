use crate::*;
use anyhow::{Result, ensure};
use std::{
    fs::OpenOptions,
    io::{Read, Write},
};
pub fn request(request: BrokerRequest) -> Result<BrokerResponse> {
    let mut pipe = OpenOptions::new()
        .read(true)
        .write(true)
        .open(BROKER_PIPE)
        .map_err(|e| {
            anyhow::anyhow!("Windows broker unavailable. Install/repair the companion service: {e}")
        })?;
    verify_server(&pipe)?;
    let bytes = serde_json::to_vec(&BrokerEnvelope {
        version: 1,
        request,
    })?;
    ensure!(bytes.len() <= 16 * 1024, "Broker request too large");
    pipe.write_all(&(bytes.len() as u32).to_be_bytes())?;
    pipe.write_all(&bytes)?;
    let mut size = [0; 4];
    pipe.read_exact(&mut size)?;
    let size = u32::from_be_bytes(size) as usize;
    ensure!(size <= 16 * 1024, "Broker response too large");
    let mut bytes = vec![0; size];
    pipe.read_exact(&mut bytes)?;
    let response: BrokerResponse = serde_json::from_slice(&bytes)?;
    ensure!(response.ok, "{}", response.message);
    Ok(response)
}

fn verify_server(pipe: &std::fs::File) -> Result<()> {
    use super::native::*;
    use std::os::windows::io::AsRawHandle;
    let mut pid = 0;
    // SAFETY: Query the actual pipe server and close our read-only process query handle.
    unsafe {
        ensure!(
            GetNamedPipeServerProcessId(pipe.as_raw_handle(), &mut pid) != 0,
            "Cannot identify broker server"
        );
        let process = OpenProcess(0x1000, 0, pid);
        ensure!(!process.is_null(), "Cannot inspect broker server");
        let mut name = [0u16; 32768];
        let mut length = name.len() as u32;
        let result = QueryFullProcessImageNameW(process, 0, name.as_mut_ptr(), &mut length);
        CloseHandle(process);
        ensure!(result != 0, "Cannot inspect broker executable");
        let path = std::path::PathBuf::from(String::from_utf16_lossy(&name[..length as usize]))
            .canonicalize()?;
        let root = crate::installed_root().canonicalize()?;
        ensure!(
            path.starts_with(root.join("versions"))
                && path.file_name().is_some_and(|n| n == "rl-broker.exe"),
            "Untrusted broker pipe server"
        );
        rl_maps::reject_reparse(&path)?;
    }
    Ok(())
}

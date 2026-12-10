use super::*;
pub(super) fn authenticate(pipe: Handle, config: &BrokerConfig) -> Result<(u32, String)> {
    let mut pid = 0;
    let role;
    // SAFETY: Windows reports the pipe client PID; query only its immutable executable path.
    unsafe {
        ensure!(
            GetNamedPipeClientProcessId(pipe, &mut pid) != 0,
            "Cannot identify IPC peer"
        );
        let process = OpenProcess(0x1000, 0, pid);
        ensure!(!process.is_null(), "Cannot inspect IPC peer");
        let mut buffer = [0u16; 32768];
        let mut size = buffer.len() as u32;
        let ok = QueryFullProcessImageNameW(process, 0, buffer.as_mut_ptr(), &mut size);
        CloseHandle(process);
        ensure!(ok != 0, "Cannot inspect IPC executable");
        let path = Path::new(&String::from_utf16_lossy(&buffer[..size as usize])).canonicalize()?;
        let root = Path::new(&config.install_root).canonicalize()?;
        role = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        ensure!(
            (path.starts_with(root.join("versions"))
                && ["rl-engine.exe", "rl-launcher.exe"].contains(&role.as_str()))
                || (path == root.join("rl-launcher.exe") && role == "rl-launcher.exe"),
            "Only installed application components may use the broker"
        );
        rl_maps::reject_reparse(&path)?;
    }
    Ok((pid, role))
}
pub(super) fn process_request(
    pipe: &mut fs::File,
    state: &mut Broker,
    pid: u32,
    role: String,
) -> Result<BrokerResponse> {
    let mut len = [0; 4];
    pipe.read_exact(&mut len)?;
    let len = u32::from_be_bytes(len) as usize;
    ensure!(len > 0 && len <= 16 * 1024, "IPC size rejected");
    let mut bytes = vec![0; len];
    pipe.read_exact(&mut bytes)?;
    let envelope: BrokerEnvelope = serde_json::from_slice(&bytes)?;
    ensure!(envelope.version == 1, "IPC version mismatch");
    let release_operation = matches!(
        envelope.request,
        BrokerRequest::ApplyUpdate { .. }
            | BrokerRequest::ConfirmHealthy { .. }
            | BrokerRequest::Rollback
    );
    ensure!(
        (role == "rl-launcher.exe" && release_operation)
            || (role == "rl-engine.exe" && !release_operation),
        "Caller role cannot perform this operation"
    );
    state.apply(envelope.request, pid)
}
pub(super) fn respond(pipe: &mut fs::File, response: &BrokerResponse) -> Result<()> {
    let bytes = serde_json::to_vec(response)?;
    pipe.write_all(&(bytes.len() as u32).to_be_bytes())?;
    pipe.write_all(&bytes)?;
    Ok(())
}

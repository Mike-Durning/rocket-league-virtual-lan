use super::*;
pub fn serve(stop: Arc<AtomicBool>) -> Result<()> {
    let config: BrokerConfig =
        serde_json::from_reader(fs::File::open(machine_root().join("broker.json"))?)?;
    ensure!(config.version == 1, "Broker configuration version mismatch");
    network_recovery::recover(&config)?;
    let state = Arc::new(Mutex::new(Broker {
        config: config.clone(),
        lease: None,
    }));
    let watch = state.clone();
    let finish = stop.clone();
    let watcher = std::thread::spawn(move || {
        while !finish.load(Ordering::Acquire) {
            if let Ok(mut s) = watch.lock() {
                let dead = s.lease.as_ref().is_some_and(|l| {
                    let mut code = 259;
                    // SAFETY: The lease owns this process handle until cleanup completes.
                    unsafe {
                        GetExitCodeProcess(l.process.as_raw_handle(), &mut code) == 0 || code != 259
                    }
                });
                if dead {
                    let _ = s.cleanup();
                }
                if s.lease.is_none() && !super::process::game_running() {
                    let _ = GameRecovery::restore();
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
    });
    let sddl = wide(&format!("D:P(A;;GA;;;SY)(A;;GA;;;{})", config.owner_sid));
    let mut descriptor = ptr::null_mut();
    // SAFETY: SDDL is constructed from the protected installation's SID; descriptor is released on exit.
    unsafe {
        ensure!(
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                sddl.as_ptr(),
                1,
                &mut descriptor,
                ptr::null_mut()
            ) != 0,
            "Cannot create pipe ACL"
        );
    }
    let attrs = SecurityAttributes {
        length: std::mem::size_of::<SecurityAttributes>() as u32,
        descriptor,
        inherit: 0,
    };
    while !stop.load(Ordering::Acquire) {
        // SAFETY: The descriptor remains valid throughout pipe creation; only local clients are accepted.
        let raw = unsafe {
            CreateNamedPipeW(
                wide(BROKER_PIPE).as_ptr(),
                3 | 0x00080000,
                8,
                1,
                32768,
                32768,
                1000,
                &attrs,
            )
        };
        if raw as isize == -1 {
            break;
        }
        // SAFETY: This File exclusively owns the new pipe handle.
        let mut pipe = unsafe { fs::File::from_raw_handle(raw) };
        // SAFETY: Synchronous control IPC; packet traffic never uses this listener.
        let connected =
            unsafe { ConnectNamedPipe(raw, ptr::null_mut()) != 0 || GetLastError() == 535 };
        if connected && !stop.load(Ordering::Acquire) {
            let mut state = state
                .lock()
                .map_err(|_| anyhow::anyhow!("Broker state poisoned"))?;
            match authenticate(raw, &state.config) {
                Ok((pid, role)) => {
                    let response = process_request(&mut pipe, &mut state, pid, role)
                        .unwrap_or_else(|e| BrokerResponse {
                            message: format!("{e:#}"),
                            ..Default::default()
                        });
                    let _ = respond(&mut pipe, &response);
                }
                Err(e) => tracing::warn!(error=%e,"Rejected local broker client"),
            }
        }
        // SAFETY: Flush the reply before disconnecting; the authenticated client is our bounded IPC implementation.
        unsafe {
            FlushFileBuffers(raw);
            DisconnectNamedPipe(raw);
        }
    }
    stop.store(true, Ordering::Release);
    let _ = watcher.join();
    if let Ok(mut s) = state.lock() {
        let _ = s.cleanup();
    }
    // SAFETY: All pipes created with the descriptor are now closed.
    unsafe {
        LocalFree(descriptor);
    }
    Ok(())
}

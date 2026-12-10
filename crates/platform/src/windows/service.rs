use crate::SERVICE_NAME;
use anyhow::Result;
use std::{
    ffi::OsString,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
use windows_service::{
    service::*,
    service_control_handler::{self, ServiceControlHandlerResult},
    service_dispatcher,
    service_manager::*,
};
windows_service::define_windows_service!(ffi_main, service_main);
mod installation;
pub use installation::{install_service, stop_service, uninstall_service};
pub fn run_service() -> Result<()> {
    service_dispatcher::start(SERVICE_NAME, ffi_main)?;
    Ok(())
}
fn service_main(_arguments: Vec<OsString>) {
    if let Err(e) = service_run() {
        tracing::error!(error=%e,"Broker service failed");
    }
}
fn service_run() -> Result<()> {
    let stop = Arc::new(AtomicBool::new(false));
    let signal = stop.clone();
    let handler = service_control_handler::register(SERVICE_NAME, move |control| match control {
        ServiceControl::Stop | ServiceControl::Shutdown => {
            signal.store(true, Ordering::Release);
            let _ = std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(crate::BROKER_PIPE);
            ServiceControlHandlerResult::NoError
        }
        ServiceControl::Interrogate => ServiceControlHandlerResult::NoError,
        _ => ServiceControlHandlerResult::NotImplemented,
    })?;
    let status = |state, controls| ServiceStatus {
        service_type: ServiceType::OWN_PROCESS,
        current_state: state,
        controls_accepted: controls,
        exit_code: ServiceExitCode::Win32(0),
        checkpoint: 0,
        wait_hint: std::time::Duration::ZERO,
        process_id: None,
    };
    handler.set_service_status(status(
        ServiceState::Running,
        ServiceControlAccept::STOP | ServiceControlAccept::SHUTDOWN,
    ))?;
    let result = supervise(stop);
    handler.set_service_status(status(ServiceState::Stopped, ServiceControlAccept::empty()))?;
    result
}

fn supervise(stop: Arc<AtomicBool>) -> Result<()> {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    let root = crate::installed_root();
    let mut failures = 0;
    while !stop.load(Ordering::Acquire) {
        let state = super::update_install::read_state(&root)?;
        let executable = root
            .join("versions")
            .join(&state.active)
            .join("rl-broker.exe");
        let launch = Command::new(executable)
            .arg("--worker")
            .stdin(Stdio::piped())
            .spawn();
        let mut child = match launch {
            Ok(child) => child,
            Err(error) if state.pending_health => {
                tracing::warn!(%error, version = %state.active, "Candidate broker did not start");
                rollback_candidate(&root, &state.active)?;
                continue;
            }
            Err(error) => return Err(error.into()),
        };
        loop {
            std::thread::sleep(std::time::Duration::from_millis(500));
            if let Some(status) = child.try_wait()? {
                failures += 1;
                if state.pending_health {
                    rollback_candidate(&root, &state.active)?;
                }
                if failures >= 3 {
                    anyhow::bail!("Repeated broker failures: {status}");
                }
                break;
            }
            let changed = super::update_install::read_state(&root)
                .map(|s| s.active != state.active)
                .unwrap_or(false);
            if stop.load(Ordering::Acquire) || changed {
                if let Some(input) = child.stdin.as_mut() {
                    let _ = input.write_all(b"stop\n");
                }
                for _ in 0..20 {
                    if child.try_wait()?.is_some() {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
                if child.try_wait()?.is_none() {
                    let _ = child.kill();
                    let _ = child.wait();
                }
                failures = 0;
                break;
            }
        }
    }
    Ok(())
}
fn rollback_candidate(root: &Path, expected: &str) -> Result<()> {
    let current = super::update_install::read_state(root)?;
    if current.active == expected && current.pending_health {
        super::update_install::rollback(root)?;
    }
    Ok(())
}
pub fn run_broker_worker() -> Result<()> {
    use std::io::BufRead;
    let stop = Arc::new(AtomicBool::new(false));
    let signal = stop.clone();
    std::thread::spawn(move || {
        let mut line = String::new();
        let _ = std::io::stdin().lock().read_line(&mut line);
        signal.store(true, Ordering::Release);
        let _ = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(crate::BROKER_PIPE);
    });
    super::broker::serve(stop)
}

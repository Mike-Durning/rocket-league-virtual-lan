use super::*;
pub fn install_service(exe: &Path) -> Result<()> {
    let manager = ServiceManager::local_computer(
        None::<&str>,
        ServiceManagerAccess::CONNECT | ServiceManagerAccess::CREATE_SERVICE,
    )?;
    let info = ServiceInfo {
        name: SERVICE_NAME.into(),
        display_name: "RL LAN Companion broker".into(),
        service_type: ServiceType::OWN_PROCESS,
        start_type: ServiceStartType::AutoStart,
        error_control: ServiceErrorControl::Normal,
        executable_path: exe.into(),
        launch_arguments: vec!["--service".into()],
        dependencies: vec![],
        account_name: None,
        account_password: None,
    };
    let service = match manager.open_service(
        SERVICE_NAME,
        ServiceAccess::START | ServiceAccess::QUERY_STATUS,
    ) {
        Ok(s) => s,
        Err(_) => {
            manager.create_service(&info, ServiceAccess::START | ServiceAccess::QUERY_STATUS)?
        }
    };
    if service.query_status()?.current_state != ServiceState::Running {
        service.start(&[] as &[&str])?;
    }
    Ok(())
}
pub fn uninstall_service() -> Result<()> {
    if !stop_service()? {
        return Ok(());
    }
    let manager = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT)?;
    let s = manager.open_service(
        SERVICE_NAME,
        ServiceAccess::STOP | ServiceAccess::DELETE | ServiceAccess::QUERY_STATUS,
    )?;
    let _ = s.stop();
    for _ in 0..100 {
        if s.query_status()?.current_state == ServiceState::Stopped {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    anyhow::ensure!(
        s.query_status()?.current_state == ServiceState::Stopped,
        "Broker service did not stop; retry uninstall"
    );
    s.delete()?;
    Ok(())
}

pub fn stop_service() -> Result<bool> {
    let manager = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT)?;
    let service = match manager.open_service(
        SERVICE_NAME,
        ServiceAccess::STOP | ServiceAccess::QUERY_STATUS,
    ) {
        Ok(service) => service,
        Err(windows_service::Error::Winapi(e)) if e.raw_os_error() == Some(1060) => {
            return Ok(false);
        }
        Err(e) => return Err(e.into()),
    };
    if service.query_status()?.current_state != ServiceState::Stopped {
        service.stop()?;
        for _ in 0..100 {
            if service.query_status()?.current_state == ServiceState::Stopped {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        anyhow::ensure!(
            service.query_status()?.current_state == ServiceState::Stopped,
            "Broker service did not stop; retry repair"
        );
    }
    Ok(true)
}

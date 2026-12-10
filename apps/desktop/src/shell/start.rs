use super::*;
pub fn run_native() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let value = |flag: &str| {
        args.windows(2)
            .find(|pair| pair[0] == flag)
            .map(|p| p[1].clone())
    };
    let root = value("--profile").map(PathBuf::from);
    let invite = value("--invite")
        .or_else(|| args.iter().find(|a| a.starts_with("rllan://")).cloned())
        .unwrap_or_default();
    if args.iter().any(|a| a == "--window") {
        return crate::window::run(root, invite);
    }
    let profile = EngineProfile::resolve(root.as_deref())?;
    if args.iter().any(|a| a == "--exit-shell") {
        if profile.root.exists() {
            DesktopInstance::notify(&profile.key()?, DesktopSignal::Exit)?;
        }
        return Ok(());
    }
    std::fs::create_dir_all(&profile.root)?;
    let signal = if args.iter().any(|a| a == "--browser-start") {
        DesktopSignal::BrowserStart
    } else if args.iter().any(|a| a == "--ensure-shell") {
        DesktopSignal::EnsureRunning
    } else {
        DesktopSignal::Open {
            invite: invite.clone(),
        }
    };
    let Some(instance) = DesktopInstance::acquire_scoped(&profile.key()?, signal)? else {
        std::process::exit(76)
    };
    let event_loop = EventLoop::<Event>::with_user_event().build()?;
    let proxy = event_loop.create_proxy();
    let activate = proxy.clone();
    instance.listen(move |signal| {
        let _ = activate.send_event(match signal {
            DesktopSignal::Open { invite } => Event::Open(invite),
            DesktopSignal::Exit => Event::Quit,
            DesktopSignal::QuitIfIdle => Event::QuitIfIdle,
            DesktopSignal::BrowserStart => Event::BrowserStart,
            DesktopSignal::EnsureRunning => return,
        });
    });
    let relay = proxy.clone();
    std::thread::spawn(move || {
        for line in std::io::stdin()
            .lock()
            .lines()
            .map_while(std::result::Result::ok)
        {
            if line == "shutdown" {
                let _ = relay.send_event(Event::QuitIfIdle);
            }
        }
    });
    let health = value("--health-file").map(PathBuf::from);
    let tray_only = args.iter().any(|a| a == "--tray-only");
    let graphics = graphics::Graphics::start(profile.clone(), proxy.clone());
    let mut shell = Shell {
        profile,
        proxy,
        initial: Some((invite, tray_only)),
        health,
        tray: None,
        graphics,
        quitting: false,
    };
    event_loop.run_app(&mut shell)?;
    Ok(())
}

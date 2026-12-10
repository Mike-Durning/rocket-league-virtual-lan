use anyhow::{Context, Result, ensure};
use std::{fs, path::Path};
mod generation;
mod session;
mod watch;

pub(crate) fn run(root: &Path, args: &[String]) -> Result<()> {
    ensure!(
        root.join("apps/desktop/Cargo.toml").is_file() && root.join("Cargo.lock").is_file(),
        "Select a Rocket League LAN Companion checkout"
    );
    let root = std::path::absolute(root)?;
    let root = root.as_path();
    let local = root.join(".local/dev");
    fs::create_dir_all(&local)?;
    let lock = fs::File::options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(local.join("coordinator.lock"))?;
    ensure!(
        lock.try_lock().is_ok(),
        "A Dev coordinator already owns this checkout"
    );
    let mut session = session::Dev::new(
        &local,
        args.windows(2)
            .find(|v| v[0] == "--port")
            .map(|v| v[1].parse())
            .transpose()?
            .unwrap_or(17878),
    )?;
    let once = args.iter().any(|v| v == "--once");
    let (events, _watcher) = watch::start(root)?;
    let mut waiting = None;
    let mut rebuild = true;
    loop {
        if rebuild {
            match generation::build(root, &local) {
                Ok(candidate) => waiting = Some(candidate),
                Err(error) => {
                    let diagnostics = format!("{error:#}\n");
                    fs::write(local.join("last-failure.txt"), &diagnostics)?;
                    use std::io::Write;
                    writeln!(std::io::stderr().lock(), "{diagnostics}")?;
                    if once {
                        return Err(error);
                    }
                    waiting = None;
                }
            }
        }
        if let Some(candidate) = waiting.as_ref() {
            if once {
                use std::io::Write;
                writeln!(std::io::stdout().lock(), "{}", candidate.display())?;
                return Ok(());
            }
            match session.promote(candidate) {
                Ok(true) => {
                    waiting = None;
                    let _ = fs::remove_file(local.join("last-failure.txt"));
                }
                Ok(false) => {}
                Err(error) => {
                    let diagnostics = format!("Dev startup failed: {error:#}\n");
                    fs::write(local.join("last-failure.txt"), &diagnostics)?;
                    use std::io::Write;
                    writeln!(std::io::stderr().lock(), "{diagnostics}")?;
                    waiting = None;
                }
            }
        }
        rebuild = if waiting.is_some() {
            match events.recv_timeout(std::time::Duration::from_secs(2)) {
                Ok(_) => true,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => false,
                Err(e) => return Err(e.into()),
            }
        } else {
            events.recv().context("Dev source watcher stopped")?;
            true
        };
        if rebuild {
            watch::debounce(&events);
        }
    }
}

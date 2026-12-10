#[tokio::main(flavor = "multi_thread", worker_threads = 2)]
async fn main() -> anyhow::Result<()> {
    let mut arguments = std::env::args_os().skip(1);
    let root = match (arguments.next(), arguments.next(), arguments.next()) {
        (None, None, None) => None,
        (Some(flag), Some(path), None) if flag == "--profile" => {
            Some(std::path::PathBuf::from(path))
        }
        _ => anyhow::bail!("Usage: rl-engine [--profile DIRECTORY]"),
    };
    let profile = rl_platform::EngineProfile::resolve(root.as_deref())?;
    let Some(_owner) = profile.acquire()? else {
        return Ok(());
    };
    #[cfg(windows)]
    {
        // A client can resolve an old image before the supervisor switches releases.
        // Consult activation under the same lock used for that switch.
        let active = rl_platform::EngineProfile::resolve(Some(&profile.root))?;
        if active.binary.canonicalize()? != std::env::current_exe()?.canonicalize()? {
            drop(_owner);
            active
                .call(rl_protocol::AppCommand::Start, uuid::Uuid::new_v4())
                .await?;
            return Ok(());
        }
    }
    let log = rl_platform::BoundedLog::open(profile.root.join("logs/engine.log"))?;
    tracing_subscriber::fmt()
        .with_ansi(false)
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "warn".into()),
        )
        .with_writer(move || log.clone())
        .init();
    let result = rl_engine::run(profile).await;
    if let Err(error) = &result {
        tracing::error!(error=%error,"Engine stopped");
    }
    result
}

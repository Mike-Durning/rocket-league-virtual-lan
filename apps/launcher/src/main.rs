#![cfg_attr(windows, windows_subsystem = "windows")]
use clap::Parser;
#[derive(Parser)]
struct Args {
    #[arg(long)]
    managed: bool,
    #[cfg(windows)]
    #[arg(long, conflicts_with_all = ["managed", "root", "invite", "uri"])]
    apply_installed_update: bool,
    #[arg(long)]
    root: Option<std::path::PathBuf>,
    #[arg(long)]
    invite: Option<String>,
    #[arg(value_name = "INVITE")]
    uri: Option<String>,
}
#[tokio::main]
async fn main() -> std::process::ExitCode {
    let args = Args::parse();
    #[cfg(windows)]
    let managed = args.managed;
    if let Err(e) = run(args).await {
        tracing::error!(error=%e,"Launcher failed");
        #[cfg(windows)]
        if !managed {
            rl_platform::show_error(&format!("{e:#}"));
        }
        return std::process::ExitCode::FAILURE;
    }
    std::process::ExitCode::SUCCESS
}
async fn run(args: Args) -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .init();
    let root = args.root.unwrap_or_else(rl_platform::installed_root);
    #[cfg(windows)]
    if args.apply_installed_update {
        use std::io::Write;
        match rl_distribution::apply_installed_update(&root).await {
            Ok(version) => writeln!(
                std::io::stdout().lock(),
                "Version {version} passed startup checks."
            )?,
            Err(error) => {
                writeln!(std::io::stderr().lock(), "{error:#}")?;
                std::process::exit(1);
            }
        }
        return Ok(());
    }
    let invite = args.invite.or(args.uri);
    if args.managed {
        if rl_distribution::managed(&root, invite.as_deref()).await? {
            std::process::exit(75);
        }
    } else {
        #[cfg(windows)]
        if !root.join("active.json").is_file() {
            let current = std::env::current_exe()?;
            if let Some(installed) = rl_platform::installed_client(current.parent().unwrap())? {
                let mut app = std::process::Command::new(installed.join("rl-desktop.exe"));
                if let Some(invite) = invite {
                    app.arg("--invite").arg(invite);
                }
                rl_distribution::hide(&mut app);
                app.spawn()?;
                return Ok(());
            }
        }
        rl_distribution::bootstrap(&root, invite.as_deref())?;
    }
    Ok(())
}

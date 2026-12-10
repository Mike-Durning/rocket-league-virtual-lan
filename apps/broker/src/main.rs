use clap::Parser;
#[derive(Parser)]
struct Args {
    #[arg(long)]
    service: bool,
    #[arg(long)]
    worker: bool,
}
fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .init();
    let args = Args::parse();
    #[cfg(windows)]
    if args.service {
        return rl_platform::run_service();
    }
    #[cfg(windows)]
    if args.worker {
        return rl_platform::run_broker_worker();
    }
    let _ = args;
    anyhow::bail!("The broker is started by Windows Service Control Manager after installation")
}

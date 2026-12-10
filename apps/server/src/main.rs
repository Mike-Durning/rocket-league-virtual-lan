use clap::Parser;
#[derive(Parser)]
#[command(about = "Self-hosted RL LAN directory, social service and optional relay")]
struct Args {
    #[arg(long)]
    config: std::path::PathBuf,
}
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .with_writer(std::io::stderr)
        .init();
    let args = Args::parse();
    rl_community::serve(rl_community::ServerConfig::read(&args.config)?).await
}

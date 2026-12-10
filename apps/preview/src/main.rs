mod access;
#[cfg(windows)]
mod desktop;
mod fanout;
mod http;
mod startup;
mod static_files;

use anyhow::{Result, ensure};
use axum::{
    Router,
    extract::DefaultBodyLimit,
    middleware,
    routing::{get, post},
};
use clap::Parser;
use rl_platform::EngineProfile;
use std::{
    net::{Ipv4Addr, SocketAddrV4},
    path::PathBuf,
    sync::Arc,
};
use tokio::sync::Semaphore;
use uuid::Uuid;

#[derive(Parser)]
#[command(about = "Review the shared Rocket League LAN Companion UI on loopback")]
struct Args {
    /// Explicit Dev profile shared with the native desktop and CLI.
    #[arg(long)]
    profile: PathBuf,
    /// The wasm-bindgen web output directory.
    #[arg(long)]
    assets: PathBuf,
    #[arg(long, default_value_t = 0)]
    port: u16,
    /// Create a private launch descriptor for a checkout-local Dev coordinator.
    #[arg(long)]
    session_file: Option<PathBuf>,
    /// Persist pairing across successful generations of the same checkout-local Dev session.
    #[arg(long)]
    pairing_file: Option<PathBuf>,
    /// End the checkout-local listener when its owning Dev coordinator closes stdin.
    #[arg(long)]
    follow_parent: bool,
}

struct Host {
    profile: EngineProfile,
    assets: PathBuf,
    authority: String,
    origin: String,
    pairing: Uuid,
    session: Uuid,
    events: fanout::Events,
    commands: Arc<Semaphore>,
    startup: startup::Startup,
}

#[tokio::main(flavor = "multi_thread", worker_threads = 2)]
async fn main() -> Result<()> {
    let args = Args::parse();
    let profile = EngineProfile::resolve(Some(&args.profile))?;
    let assets = args.assets.canonicalize()?;
    ensure!(
        assets.join("rl_desktop.js").is_file() && assets.join("rl_desktop_bg.wasm").is_file(),
        "Assemble the browser package before starting review"
    );
    let bound =
        tokio::net::TcpListener::bind(SocketAddrV4::new(Ipv4Addr::LOCALHOST, args.port)).await?;
    let authority = bound.local_addr()?.to_string();
    let credentials = access::Credentials::open(args.pairing_file.as_deref())?;
    let host = Arc::new(Host {
        events: fanout::Events::new(profile.clone()),
        profile,
        assets,
        origin: format!("http://{authority}"),
        authority,
        pairing: credentials.pairing,
        session: credentials.session,
        commands: Arc::new(Semaphore::new(16)),
        startup: Default::default(),
    });
    let launch = serde_json::json!({"url":format!("{}/#pair={}",host.origin,host.pairing),"origin":host.origin});
    if let Some(path) = args.session_file {
        rl_platform::write_private_file(&path, &serde_json::to_vec(&launch)?)?;
    } else {
        use std::io::Write;
        writeln!(
            std::io::stdout().lock(),
            "{}",
            launch["url"].as_str().unwrap()
        )?;
    }
    let app = Router::new()
        .route("/", get(http::index))
        .route("/web/{name}", get(http::script))
        .route("/pkg/{*asset}", get(http::asset))
        .route("/api/pair", post(access::pair))
        .route("/api/events", get(http::events))
        .route("/api/status", get(http::status))
        .route("/api/call", post(http::call))
        .layer(DefaultBodyLimit::max(rl_protocol::MAX_CONTROL_BYTES))
        .layer(middleware::from_fn_with_state(host.clone(), access::guard))
        .with_state(host);
    let serving = axum::serve(bound, app);
    if args.follow_parent {
        use std::future::IntoFuture;
        use tokio::io::AsyncReadExt;
        let mut stdin = tokio::io::stdin();
        let mut signal = [0u8; 1];
        tokio::select! {
            result = serving.into_future() => result?,
            result = stdin.read(&mut signal) => { result?; }
        }
    } else {
        serving.await?;
    }
    Ok(())
}

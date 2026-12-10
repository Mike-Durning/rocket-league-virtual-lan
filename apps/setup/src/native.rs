use clap::Parser;
use eframe::egui;
use std::path::PathBuf;
#[derive(Parser)]
struct Args {
    #[arg(long)]
    elevated: bool,
    #[arg(long)]
    uninstall: bool,
    #[arg(long)]
    payload: Option<PathBuf>,
    #[arg(long)]
    driver: Option<PathBuf>,
    #[arg(long)]
    profile: Option<PathBuf>,
    #[arg(long)]
    owner_sid: Option<String>,
    #[arg(long)]
    user_data: Option<PathBuf>,
}
pub(crate) fn run() {
    let args = Args::parse();
    if args.elevated {
        let result = operation(&args);
        #[cfg(windows)]
        if let Err(e) = &result {
            rl_platform::show_error(&format!("Setup: {e:#}"));
        }
        if let Some(data) = &args.user_data {
            let _ = std::fs::create_dir_all(data);
            let _ = std::fs::write(
                data.join("setup-result.txt"),
                match &result {
                    Ok(()) => "Setup completed".into(),
                    Err(e) => format!("Setup failed: {e:#}"),
                },
            );
        }
        return;
    }
    let mut options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_app_id("RLLanCompanion.Setup")
            .with_title("RL LAN Companion setup")
            .with_inner_size([700.0, 520.0]),
        ..Default::default()
    };
    rl_desktop::configure(&mut options.wgpu_options);
    let _ = eframe::run_native(
        "RL LAN Companion setup",
        options,
        Box::new(move |_| Ok(Box::new(Setup::new(args)))),
    );
}
fn operation(args: &Args) -> anyhow::Result<()> {
    if args.uninstall {
        return rl_distribution::uninstall();
    }
    let source = args
        .payload
        .clone()
        .unwrap_or(std::env::current_exe()?.parent().unwrap().to_path_buf());
    rl_distribution::install(
        &source,
        args.driver.as_deref(),
        args.owner_sid
            .as_deref()
            .ok_or_else(|| anyhow::anyhow!("Original user SID is required"))?,
        args.user_data
            .as_deref()
            .ok_or_else(|| anyhow::anyhow!("Original user data directory is required"))?,
    )
}
struct Setup {
    screen: rl_desktop::SetupScreen,
    profile: Option<PathBuf>,
    receiver: Option<std::sync::mpsc::Receiver<String>>,
}
impl Setup {
    fn new(args: Args) -> Self {
        let source = args
            .payload
            .unwrap_or_else(super::installed_update::default_payload);
        let driver = args
            .driver
            .unwrap_or_else(|| source.join("driver/OemVista.inf"));
        Self {
            profile: args.profile,
            screen: rl_desktop::SetupScreen::new(
                source.to_string_lossy().into(),
                driver.to_string_lossy().into(),
                rl_protocol_available(),
            ),
            receiver: None,
        }
    }
    fn begin(&mut self, action: rl_desktop::SetupAction, ctx: egui::Context) {
        let profile = self.profile.clone();
        let payload = self.screen.payload.clone();
        let driver = self.screen.driver.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        self.receiver = Some(rx);
        self.screen.busy = true;
        let update = matches!(action, rl_desktop::SetupAction::ApplyUpdate);
        self.screen.status = if update {
            "Checking the installed MSI and protected startup…"
        } else {
            "Waiting for Windows administrator confirmation…"
        }
        .into();
        std::thread::spawn(move || {
            let result = (|| -> anyhow::Result<()> {
                if update {
                    tx.send(super::installed_update::run()?)?;
                    ctx.request_repaint();
                    return Ok(());
                }
                let data = rl_platform::EngineProfile::resolve(profile.as_deref())?.root;
                std::fs::create_dir_all(&data)?;
                let result_path = data.join("setup-result.txt");
                let _ = std::fs::remove_file(&result_path);
                #[cfg(windows)]
                {
                    let sid = rl_platform::current_sid()?;
                    let exe = std::env::current_exe()?;
                    let args = format!(
                        "--elevated {} --payload {} --driver {} --owner-sid {} --user-data {}",
                        if matches!(action, rl_desktop::SetupAction::Uninstall) {
                            "--uninstall"
                        } else {
                            ""
                        },
                        quote(&payload),
                        quote(&driver),
                        quote(&sid),
                        quote(&data.to_string_lossy())
                    );
                    rl_platform::elevate_setup(&exe, &args)?;
                }
                for _ in 0..300 {
                    if let Ok(status) = std::fs::read_to_string(&result_path) {
                        tx.send(status)?;
                        ctx.request_repaint();
                        return Ok(());
                    }
                    std::thread::sleep(std::time::Duration::from_millis(500));
                }
                anyhow::bail!(
                    "Setup has not reported completion; check the Windows confirmation dialog"
                )
            })();
            if let Err(e) = result {
                let _ = tx.send(format!("{e:#}"));
                ctx.request_repaint();
            }
        });
    }
}
impl eframe::App for Setup {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        if let Some(rx) = &self.receiver
            && let Ok(status) = rx.try_recv()
        {
            self.screen.status = status;
            self.screen.busy = false;
        }
        if let Some(action) = self.screen.show(ui) {
            self.begin(action, ui.ctx().clone());
        }
    }
}
fn quote(s: &str) -> String {
    let mut out = String::from("\"");
    let mut slashes = 0;
    for c in s.chars() {
        if c == '\\' {
            slashes += 1;
        } else {
            if c == '"' {
                out.extend(std::iter::repeat_n('\\', slashes * 2 + 1));
            } else {
                out.extend(std::iter::repeat_n('\\', slashes));
            }
            out.push(c);
            slashes = 0;
        }
    }
    out.extend(std::iter::repeat_n('\\', slashes * 2));
    out.push('"');
    out
}
fn rl_protocol_available() -> bool {
    option_env!("RLLAN_PUBLISHER_KEY").is_some()
}

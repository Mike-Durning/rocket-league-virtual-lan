use crate::{
    app::{Companion, WindowEvent},
    native_connection,
};
use anyhow::Result;
use eframe::egui;
use std::{
    io::{BufRead, Write},
    path::PathBuf,
};

pub(crate) fn run(profile: Option<PathBuf>, invite: String) -> Result<()> {
    let profile_id = rl_platform::EngineProfile::resolve(profile.as_deref())?;
    std::fs::create_dir_all(&profile_id.root)?;
    let app_id = format!("RLLanCompanion.{}", profile_id.key()?);
    let custom = profile_id.root != rl_platform::EngineProfile::resolve(None)?.root;
    let title = if custom {
        format!(
            "RL LAN Companion — {}",
            profile_id
                .root
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
        )
    } else {
        "RL LAN Companion".to_owned()
    };
    let local = profile_id.root.join("desktop-ui.ron");
    if !local.exists()
        && let Some(previous) = eframe::storage_dir(&app_id).map(|dir| dir.join("app.ron"))
        && previous.is_file()
    {
        std::fs::copy(previous, &local)?;
    }
    let mut options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_app_id(app_id)
            .with_title(title)
            .with_inner_size([1100.0, 700.0])
            .with_min_inner_size(crate::geometry::MIN_INNER_SIZE),
        persist_window: true,
        persistence_path: Some(local),
        centered: true,
        ..Default::default()
    };
    crate::renderer::configure(&mut options.wgpu_options);
    let (drained, completion) = std::sync::mpsc::channel();
    let result = eframe::run_native(
        "RL LAN Companion",
        options,
        Box::new(move |cc| {
            let (tx, rx) = std::sync::mpsc::channel();
            let ctx = cc.egui_ctx.clone();
            std::thread::spawn(move || {
                for line in std::io::stdin()
                    .lock()
                    .lines()
                    .map_while(std::result::Result::ok)
                {
                    let Ok(value) = serde_json::from_str::<serde_json::Value>(&line) else {
                        continue;
                    };
                    let event = if value["close"] == true {
                        WindowEvent::Close
                    } else {
                        WindowEvent::Open(value["invite"].as_str().unwrap_or_default().into())
                    };
                    if tx.send(event).is_err() {
                        break;
                    }
                    ctx.request_repaint();
                }
                let _ = tx.send(WindowEvent::Close);
                ctx.request_repaint();
            });
            let connection = native_connection::connect(cc.egui_ctx.clone(), profile, drained);
            Ok(Box::new(Companion::new(cc, connection, rx, invite)))
        }),
    )
    .map_err(|e| anyhow::anyhow!("{e}"));
    let _ = completion.recv();
    result
}
pub(crate) fn request_shell_exit() {
    let _ = std::io::stdout().lock().write_all(b"quit\n");
    let _ = std::io::stdout().flush();
}

pub(crate) fn signal_first_view() {
    static READY: std::sync::Once = std::sync::Once::new();
    READY.call_once(|| {
        std::thread::spawn(|| {
            let mut out = std::io::stdout().lock();
            let _ = out.write_all(b"painted\n");
            let _ = out.flush();
        });
    });
}

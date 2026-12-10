mod graphics;
mod start;
use crate::tray::Tray;
use anyhow::{Context, Result};
use rl_platform::{DesktopInstance, DesktopSignal, EngineProfile};
use rl_protocol::*;
pub use start::run_native;
use std::{
    io::{BufRead, BufReader, Write},
    path::PathBuf,
    process::{Child, Command, Stdio},
};
use winit::{
    application::ApplicationHandler,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy},
    window::WindowId,
};

pub(crate) enum Event {
    Open(String),
    GraphicsError(String),
    BrowserStart,
    Painted,
    Count(usize),
    QuitIfIdle,
    Quit,
    Exited,
}

struct Shell {
    profile: EngineProfile,
    proxy: EventLoopProxy<Event>,
    initial: Option<(String, bool)>,
    health: Option<PathBuf>,
    tray: Option<Tray>,
    graphics: graphics::Graphics,
    quitting: bool,
}
impl ApplicationHandler<Event> for Shell {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let Some((invite, only)) = self.initial.take() else {
            return;
        };
        match Tray::new(self.proxy.clone()) {
            Ok(tray) => self.tray = Some(tray),
            Err(e) => {
                rl_platform::show_error(&e.to_string());
                event_loop.exit();
                return;
            }
        }
        let (profile, proxy) = (self.profile.clone(), self.proxy.clone());
        std::thread::spawn(move || {
            let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            else {
                return;
            };
            rt.block_on(async {
                match profile.call(AppCommand::Start, uuid::Uuid::new_v4()).await {
                    Ok(_) => {
                        let options = profile
                            .call(AppCommand::GetSettings, uuid::Uuid::new_v4())
                            .await
                            .ok()
                            .and_then(|v| serde_json::from_value::<SettingsView>(v).ok());
                        let open = !invite.is_empty()
                            || !(only || options.is_some_and(|s| s.engine.start_tray_only));
                        if open {
                            let _ = proxy.send_event(Event::Open(invite));
                        }
                        if !open {
                            let _ = proxy.send_event(Event::Painted);
                        }
                    }
                    Err(_) => {
                        let _ = proxy.send_event(Event::Open(invite));
                    }
                }
                loop {
                    if let Ok(mut stream) = profile.observe(false).await {
                        while let Ok(reply) =
                            read_bounded::<_, ControlReply>(&mut stream, MAX_SNAPSHOT_BYTES).await
                        {
                            let Ok(view) = reply.result.and_then(|v| {
                                serde_json::from_value::<AppSnapshot>(v).map_err(|e| {
                                    ControlError::new(ErrorCode::Invalid, e.to_string())
                                })
                            }) else {
                                break;
                            };
                            if proxy.send_event(Event::Count(view.unread_jobs)).is_err() {
                                return;
                            }
                        }
                    }
                    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                }
            });
        });
    }
    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: Event) {
        match event {
            Event::Open(invite) if !self.quitting => {
                if let Err(e) = self.graphics.open(invite) {
                    rl_platform::show_error(&e.to_string())
                }
            }
            Event::BrowserStart => {
                let (profile, proxy) = (self.profile.clone(), self.proxy.clone());
                std::thread::spawn(move || {
                    if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                    {
                        let options = rt
                            .block_on(profile.call(AppCommand::GetSettings, uuid::Uuid::new_v4()))
                            .ok()
                            .and_then(|v| serde_json::from_value::<SettingsView>(v).ok());
                        if options.is_some_and(|s| !s.engine.start_tray_only) {
                            let _ = proxy.send_event(Event::Open(String::new()));
                        }
                    }
                });
            }
            Event::GraphicsError(e) => rl_platform::show_error(&e),
            Event::Painted => {
                if let Some(path) = self.health.take() {
                    std::thread::spawn(move || {
                        let _ = std::fs::OpenOptions::new()
                            .write(true)
                            .create_new(true)
                            .open(path);
                    });
                }
            }
            Event::QuitIfIdle => {
                let (profile, proxy) = (self.profile.clone(), self.proxy.clone());
                std::thread::spawn(move || {
                    if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        && !rl_platform::observe_game().running
                        && rt
                            .block_on(profile.call(AppCommand::StopForUpdate, uuid::Uuid::new_v4()))
                            .err()
                            .is_none_or(|e| e.code == ErrorCode::Stopped)
                    {
                        let _ = proxy.send_event(Event::Quit);
                    }
                });
            }
            Event::Count(n) => {
                if let Some(tray) = &mut self.tray
                    && let Err(error) = tray.count(n)
                {
                    tracing::warn!(%error, "Could not update the tray notification count");
                }
            }
            Event::Quit if !self.quitting => {
                self.quitting = true;
                let closed = self.graphics.close();
                let (p, proxy) = (self.profile.clone(), self.proxy.clone());
                std::thread::spawn(move || {
                    let _ = closed.recv();
                    if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                    {
                        rt.block_on(async {
                            if p.call(AppCommand::Shutdown, uuid::Uuid::new_v4())
                                .await
                                .is_ok()
                            {
                                while p
                                    .call(AppCommand::Status, uuid::Uuid::new_v4())
                                    .await
                                    .is_ok_and(|r| r["running"] == true)
                                {
                                    tokio::time::sleep(std::time::Duration::from_millis(150)).await;
                                }
                            }
                        });
                    }
                    let _ = proxy.send_event(Event::Exited);
                });
            }
            Event::Exited => event_loop.exit(),
            _ => {}
        }
    }
    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, _: WindowEvent) {}
}

use crate::{
    app::Companion,
    connection::{EngineConnection, Inbox},
    picking::Targets,
};
use js_sys::Function;
use rl_protocol::{AppCommand, AppSnapshot, ControlResult};
use std::{cell::RefCell, rc::Rc};
use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

/// Browser glue supplies transport and pointer coordinates. The shared Rust app owns the UI.
#[wasm_bindgen]
pub struct WebCompanion {
    runner: eframe::WebRunner,
    inbox: Rc<RefCell<Option<Inbox>>>,
    targets: Targets,
    #[cfg(feature = "review-tools")]
    benchmark: bool,
}

#[wasm_bindgen]
impl WebCompanion {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self::default()
    }

    pub async fn start(
        &self,
        canvas: HtmlCanvasElement,
        on_change: Function,
        submit: Function,
        setup: bool,
    ) -> Result<(), JsValue> {
        let inbox_slot = self.inbox.clone();
        let targets = self.targets.clone();
        #[cfg(feature = "review-tools")]
        let benchmark = self.benchmark;
        targets.on_change(on_change);
        let mut options = eframe::WebOptions::default();
        crate::renderer::configure(&mut options.wgpu_options);
        self.runner
            .start(
                canvas,
                options,
                Box::new(move |cc| {
                    if setup {
                        let mut screen =
                            crate::SetupScreen::new(String::new(), String::new(), false);
                        screen.review_targets(targets);
                        return Ok(Box::new(screen) as Box<dyn eframe::App>);
                    }
                    let inbox = Inbox::new(cc.egui_ctx.clone());
                    *inbox_slot.borrow_mut() = Some(inbox.clone());
                    let engine = EngineConnection::new(inbox, move |command: AppCommand| {
                        let Ok(payload) = serde_json::to_string(&command) else {
                            return false;
                        };
                        submit
                            .call1(&JsValue::NULL, &payload.into())
                            .ok()
                            .and_then(|v| v.as_bool())
                            .unwrap_or(false)
                    });
                    let mut app = Companion::new(cc, engine, String::new());
                    app.targets = targets;
                    #[cfg(feature = "review-tools")]
                    if benchmark {
                        app.page = crate::app::Page::Maps;
                    }
                    Ok(Box::new(app))
                }),
            )
            .await
    }

    pub fn hit_test(&self, x: f32, y: f32) -> Option<String> {
        serde_json::to_string(&self.targets.at(x, y)?).ok()
    }
    pub fn lookup(&self, id: &str) -> Option<String> {
        serde_json::to_string(&self.targets.lookup(id)?).ok()
    }
    pub fn snapshot(&self, snapshot: &str) -> Result<(), JsValue> {
        let view: AppSnapshot =
            serde_json::from_str(snapshot).map_err(|e| JsValue::from_str(&e.to_string()))?;
        if let Some(inbox) = &*self.inbox.borrow() {
            inbox.snapshot(view);
        }
        Ok(())
    }
    pub fn configure_review(&self, tracking: bool) {
        self.targets.track(tracking);
    }
    #[cfg(feature = "review-tools")]
    pub fn configure_benchmark(&mut self, enabled: bool) {
        self.benchmark = enabled;
        self.targets.measure(enabled);
    }
    #[cfg(feature = "review-tools")]
    pub fn request_frame(&self) {
        if let Some(inbox) = &*self.inbox.borrow() {
            inbox.repaint();
        }
    }
    #[cfg(feature = "review-tools")]
    pub fn take_frame_times(&self) -> Vec<f64> {
        self.targets.take_frames()
    }

    #[cfg(feature = "review-tools")]
    pub fn sample(&self, benchmark: bool) {
        if let Some(inbox) = &*self.inbox.borrow() {
            let maps = if benchmark {
                (0..512)
                    .map(|i| rl_protocol::MapSummary {
                        id: format!("sample-{i:04}"),
                        name: format!("Course {i:04}"),
                        author: "Review fixture".into(),
                        bytes: 1_651_591,
                        ..Default::default()
                    })
                    .collect()
            } else {
                [
                    ("rings", "Rings", "Workshop"),
                    ("training", "Training Arena", "Community"),
                ]
                .into_iter()
                .map(|(id, name, author)| rl_protocol::MapSummary {
                    id: id.into(),
                    name: name.into(),
                    author: author.into(),
                    bytes: 1651591,
                    ..Default::default()
                })
                .collect()
            };
            inbox.snapshot(AppSnapshot {
                revision: 1,
                status: "Sample map library".into(),
                maps,
                ..Default::default()
            });
        }
    }
    pub fn disconnected(&self, confirmed_stopped: Option<bool>) {
        if let Some(inbox) = &*self.inbox.borrow() {
            if confirmed_stopped.unwrap_or(true) {
                inbox.stopped();
            } else {
                inbox.unavailable(None);
            }
        }
    }
    pub fn reply(&self, operation: &str, result: &str) -> Result<(), JsValue> {
        let command: AppCommand =
            serde_json::from_str(operation).map_err(|e| JsValue::from_str(&e.to_string()))?;
        let result: ControlResult =
            serde_json::from_str(result).map_err(|e| JsValue::from_str(&e.to_string()))?;
        if let Some(inbox) = &*self.inbox.borrow() {
            inbox.reply(command, result);
        }
        Ok(())
    }
    pub fn destroy(&self) {
        self.runner.destroy();
    }
}

impl Default for WebCompanion {
    fn default() -> Self {
        Self {
            runner: eframe::WebRunner::new(),
            inbox: Default::default(),
            targets: Default::default(),
            #[cfg(feature = "review-tools")]
            benchmark: false,
        }
    }
}

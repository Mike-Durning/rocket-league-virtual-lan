use eframe::egui;
use serde::Serialize;
use std::{cell::RefCell, rc::Rc};

#[derive(Clone, PartialEq, Serialize)]
pub(crate) struct Target {
    id: String,
    name: String,
    role: &'static str,
    rect: [f32; 4],
    #[serde(skip)]
    order: egui::Order,
}

#[derive(Default)]
struct Layout {
    tracking: bool,
    viewport: Option<egui::Rect>,
    drawing: Vec<Target>,
    visible: Vec<Target>,
    #[cfg(target_arch = "wasm32")]
    changed: Option<js_sys::Function>,
    #[cfg(all(target_arch = "wasm32", feature = "review-tools"))]
    clock: Option<web_sys::Performance>,
    #[cfg(all(target_arch = "wasm32", feature = "review-tools"))]
    started: f64,
    #[cfg(all(target_arch = "wasm32", feature = "review-tools"))]
    frames: Vec<f64>,
}

#[derive(Clone, Default)]
pub(crate) struct Targets(Rc<RefCell<Layout>>);

impl Targets {
    #[cfg(any(test, target_arch = "wasm32"))]
    pub fn track(&self, tracking: bool) {
        let mut layout = self.0.borrow_mut();
        layout.tracking = tracking;
        layout.visible.clear();
        layout.drawing.clear();
    }
    #[cfg(all(target_arch = "wasm32", feature = "review-tools"))]
    pub fn measure(&self, enabled: bool) {
        self.0.borrow_mut().clock = enabled
            .then(web_sys::window)
            .flatten()
            .and_then(|w| w.performance());
    }
    #[cfg(all(target_arch = "wasm32", feature = "review-tools"))]
    pub fn take_frames(&self) -> Vec<f64> {
        std::mem::take(&mut self.0.borrow_mut().frames)
    }
    pub fn begin(&self, viewport: egui::Rect) {
        let mut layout = self.0.borrow_mut();
        #[cfg(all(target_arch = "wasm32", feature = "review-tools"))]
        if let Some(clock) = &layout.clock {
            layout.started = clock.now();
        }
        layout.viewport = layout.tracking.then_some(viewport);
        layout.drawing.clear();
    }

    pub fn widget(
        &self,
        ui: &egui::Ui,
        response: &egui::Response,
        id: impl Into<String>,
        name: impl Into<String>,
        role: &'static str,
    ) {
        self.record(
            response.interact_rect.intersect(ui.clip_rect()),
            response.layer_id.order,
            id,
            name,
            role,
        );
    }

    pub fn heading(&self, ui: &mut egui::Ui, id: impl Into<String>, text: &str) {
        ui.heading(text).review(self, id, text, "heading");
    }

    fn record(
        &self,
        rect: egui::Rect,
        order: egui::Order,
        id: impl Into<String>,
        name: impl Into<String>,
        role: &'static str,
    ) {
        let mut layout = self.0.borrow_mut();
        let Some(viewport) = layout.viewport else {
            return;
        };
        let rect = rect.intersect(viewport);
        if !rect.is_positive() || !viewport.is_positive() {
            return;
        }
        let offset = rect.min - viewport.min;
        layout.drawing.push(Target {
            id: id.into(),
            name: name.into(),
            role,
            order,
            rect: [
                offset.x / viewport.width(),
                offset.y / viewport.height(),
                rect.width() / viewport.width(),
                rect.height() / viewport.height(),
            ],
        });
    }

    pub fn finish(&self) {
        let mut layout = self.0.borrow_mut();
        #[cfg(all(target_arch = "wasm32", feature = "review-tools"))]
        if let Some(clock) = &layout.clock
            && layout.frames.len() < 320
        {
            let elapsed = clock.now() - layout.started;
            layout.frames.push(elapsed);
        }
        if layout.drawing == layout.visible {
            return;
        }
        let next = std::mem::take(&mut layout.drawing);
        layout.drawing = std::mem::replace(&mut layout.visible, next);
        #[cfg(target_arch = "wasm32")]
        if let Some(callback) = layout.changed.clone() {
            drop(layout);
            let _ = callback.call0(&wasm_bindgen::JsValue::NULL);
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub fn on_change(&self, callback: js_sys::Function) {
        self.0.borrow_mut().changed = Some(callback);
    }

    #[cfg(any(test, target_arch = "wasm32"))]
    pub fn at(&self, x: f32, y: f32) -> Option<Target> {
        self.0
            .borrow()
            .visible
            .iter()
            .filter(|t| {
                let [left, top, w, h] = t.rect;
                x >= left && y >= top && x <= left + w && y <= top + h
            })
            .min_by(|a, b| {
                b.order
                    .cmp(&a.order)
                    .then_with(|| (a.rect[2] * a.rect[3]).total_cmp(&(b.rect[2] * b.rect[3])))
            })
            .cloned()
    }

    #[cfg(any(test, target_arch = "wasm32"))]
    pub fn lookup(&self, id: &str) -> Option<Target> {
        self.0.borrow().visible.iter().find(|t| t.id == id).cloned()
    }
}

/// Attach a stable review target to the painted, clipped response without changing interaction.
pub(crate) trait ReviewTarget {
    fn review(
        self,
        targets: &Targets,
        id: impl Into<String>,
        name: impl Into<String>,
        role: &'static str,
    ) -> Self;
}
impl ReviewTarget for egui::Response {
    fn review(
        self,
        targets: &Targets,
        id: impl Into<String>,
        name: impl Into<String>,
        role: &'static str,
    ) -> Self {
        targets.record(self.interact_rect, self.layer_id.order, id, name, role);
        self
    }
}

#[cfg(test)]
mod tests;

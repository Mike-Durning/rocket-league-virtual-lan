use crate::app::Companion;
use eframe::egui;
use rl_protocol::{AppCommand, WindowPlacement};
use std::time::{Duration, Instant};
use windows::Win32::{
    Foundation::RECT,
    Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect},
};

pub(crate) const MIN_INNER_SIZE: [f32; 2] = [600.0, 380.0];

fn work_area(rect: RECT) -> Option<(i32, i32, u32, u32)> {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: Both stack buffers live through the calls and info has the required size.
    unsafe {
        GetMonitorInfoW(MonitorFromRect(&rect, MONITOR_DEFAULTTONEAREST), &mut info)
            .ok()
            .ok()?;
    }
    let r = info.rcWork;
    Some((
        r.left,
        r.top,
        (r.right - r.left) as u32,
        (r.bottom - r.top) as u32,
    ))
}
fn physical_size(size: egui::Vec2, scale: f32) -> [u32; 2] {
    [
        (size.x * scale).round() as u32,
        (size.y * scale).round() as u32,
    ]
}
fn outer_bounds(left: i32, top: i32, size: [u32; 2]) -> RECT {
    RECT {
        left,
        top,
        right: left.saturating_add_unsigned(size[0].max(1)),
        bottom: top.saturating_add_unsigned(size[1].max(1)),
    }
}
fn centered(
    area: (i32, i32, u32, u32),
    saved: Option<&WindowPlacement>,
    scale: f32,
    frame: egui::Vec2,
) -> (egui::Pos2, egui::Vec2) {
    let (x, y, width, height) = area;
    let work = egui::vec2(width as f32, height as f32) / scale;
    let available = (work - frame).max(egui::Vec2::ZERO);
    let minimum = egui::Vec2::from(MIN_INNER_SIZE).min(available);
    let size = if let Some(saved) = saved {
        egui::vec2(saved.width as f32, saved.height as f32).clamp(minimum, available)
    } else {
        const ASPECT: f32 = 16.0 / 9.0;
        let target = work * 0.75 - frame;
        let width = target
            .x
            .min(target.y * ASPECT)
            .max(minimum.x.max(minimum.y * ASPECT))
            .min(available.x.min(available.y * ASPECT));
        egui::vec2(width, width / ASPECT).max(minimum)
    };
    let origin = egui::pos2(x as f32 / scale, y as f32 / scale) + (available - size) * 0.5;
    (origin, size)
}
impl Companion {
    pub(crate) fn update_geometry(&mut self, ctx: &egui::Context) {
        let info = ctx.input(|i| i.viewport().clone());
        let scale = ctx.pixels_per_point();
        if !self.local.placed {
            let frame = info
                .outer_rect
                .zip(info.inner_rect)
                .map(|(outer, inner)| (outer.size() - inner.size()).max(egui::Vec2::ZERO))
                .unwrap_or_default();
            let bounds = if let Some(saved) = &self.local.window {
                let size = self.local.outer_size_px.unwrap_or_else(|| {
                    // Older profiles and external placement edits only have the client size in points.
                    physical_size(
                        egui::vec2(saved.width as f32, saved.height as f32) + frame,
                        scale,
                    )
                });
                outer_bounds(saved.x, saved.y, size)
            } else if let Some(outer) = info.outer_rect {
                outer_bounds(
                    (outer.min.x * scale).round() as i32,
                    (outer.min.y * scale).round() as i32,
                    physical_size(outer.size(), scale),
                )
            } else {
                outer_bounds(0, 0, [1, 1])
            };
            if let Some(area) = work_area(bounds) {
                let (pos, size) = centered(area, self.local.window.as_ref(), scale, frame);
                ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(
                    size.min(MIN_INNER_SIZE.into()),
                ));
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
                ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos));
                self.local.placed = true;
            }
            return;
        }
        if info.maximized == Some(true) || info.minimized == Some(true) {
            return;
        }
        if let (Some(outer), Some(inner)) = (info.outer_rect, info.inner_rect) {
            self.local.outer_size_px = Some(physical_size(outer.size(), scale));
            let actual = WindowPlacement {
                x: (outer.min.x * scale).round() as i32,
                y: (outer.min.y * scale).round() as i32,
                width: inner.width().round() as u32,
                height: inner.height().round() as u32,
            };
            if self.local.window.as_ref() != Some(&actual) {
                self.local.window = Some(actual.clone());
                self.local.last_geometry = Some((actual, Instant::now()));
                ctx.request_repaint_after(Duration::from_millis(450));
            } else if self
                .local
                .last_geometry
                .as_ref()
                .is_some_and(|(_, t)| t.elapsed() >= Duration::from_millis(400))
                && !self.view.settings.frontend_revision.is_empty()
            {
                self.local.last_geometry = None;
                if self.view.settings.frontend.window.as_ref() != Some(&actual) {
                    self.send(AppCommand::SetPlacement {
                        revision: self.view.settings.frontend_revision.clone(),
                        window: Some(actual),
                    });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reset_and_saved_size_fit_on_offset_monitor() {
        let (pos, size) = centered((-1920, 120, 1920, 1080), None, 1.0, egui::Vec2::ZERO);
        assert_eq!(size, egui::vec2(1440.0, 810.0));
        assert_eq!(pos, egui::pos2(-1680.0, 255.0));
        let old = WindowPlacement {
            x: 4900,
            y: -200,
            width: 2300,
            height: 1600,
        };
        let frame = egui::vec2(16.0, 40.0);
        let (pos, size) = centered((100, 50, 1200, 900), Some(&old), 1.25, frame);
        assert_eq!(pos, egui::pos2(80.0, 40.0));
        assert_eq!(size + frame, egui::vec2(960.0, 720.0));
    }

    #[test]
    fn scaled_reset_centers_the_frame_and_preserves_widescreen_at_minimum_height() {
        let frame = egui::vec2(12.0, 34.0);
        let (pos, size) = centered((0, 0, 1280, 720), None, 1.5, frame);
        assert_eq!(size.y, 380.0);
        assert!((size.x / size.y - 16.0 / 9.0).abs() < 0.001);
        let outer_center = (pos + (size + frame) * 0.5) * 1.5;
        assert!(outer_center.distance(egui::pos2(640.0, 360.0)) < 0.01);

        let (pos, size) = centered((0, 0, 500, 360), None, 1.25, frame);
        assert_eq!(pos, egui::Pos2::ZERO);
        assert_eq!(size + frame, egui::vec2(400.0, 288.0));
    }
}

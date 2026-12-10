use crate::{shell::Event, tray_badge::Badge};
use anyhow::Result;
use tray_icon::{
    MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
    menu::{Menu, MenuEvent, MenuItem},
};
use winit::event_loop::EventLoopProxy;

pub(crate) struct Tray {
    handle: TrayIcon,
    badge: Badge,
    tooltip_count: usize,
}

fn tooltip(unread: usize) -> String {
    if unread == 0 {
        "RL LAN Companion".into()
    } else {
        format!("RL LAN Companion · {unread} unread")
    }
}

impl Tray {
    pub fn new(proxy: EventLoopProxy<Event>) -> Result<Self> {
        let menu = Menu::new();
        let open = MenuItem::new("Open companion", true, None);
        let quit = MenuItem::new("Exit companion", true, None);
        menu.append(&open)?;
        menu.append(&quit)?;
        let (open_id, quit_id) = (open.id().clone(), quit.id().clone());
        let menus = proxy.clone();
        MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
            if event.id == open_id {
                let _ = menus.send_event(Event::Open(String::new()));
            }
            if event.id == quit_id {
                let _ = menus.send_event(Event::Quit);
            }
        }));
        TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
            if matches!(
                event,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
            ) {
                let _ = proxy.send_event(Event::Open(String::new()));
            }
        }));
        let badge = Badge::for_count(0);
        Ok(Self {
            handle: TrayIconBuilder::new()
                .with_menu(Box::new(menu))
                .with_menu_on_left_click(false)
                .with_tooltip(tooltip(0))
                .with_icon(badge.icon()?)
                .build()?,
            badge,
            tooltip_count: 0,
        })
    }

    pub fn count(&mut self, unread: usize) -> Result<()> {
        let badge = Badge::for_count(unread);
        if badge != self.badge {
            self.handle.set_icon(Some(badge.icon()?))?;
            self.badge = badge;
        }
        if unread != self.tooltip_count {
            self.handle.set_tooltip(Some(tooltip(unread)))?;
            self.tooltip_count = unread;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::tooltip;

    #[test]
    fn tooltip_reports_the_full_count_above_the_badge_limit() {
        assert_eq!(tooltip(0), "RL LAN Companion");
        assert_eq!(tooltip(17), "RL LAN Companion · 17 unread");
    }
}

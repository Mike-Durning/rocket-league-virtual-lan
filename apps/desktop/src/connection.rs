use eframe::egui;
use rl_protocol::{AppCommand, AppSnapshot, ControlError, ControlResult, ErrorCode};
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
};

pub(crate) struct Reply {
    pub command: AppCommand,
    pub result: ControlResult,
}
#[derive(Default)]
struct Received {
    view: Option<(AppSnapshot, bool)>,
    replies: VecDeque<Reply>,
}

#[derive(Clone)]
pub(crate) struct Inbox {
    data: Arc<Mutex<Received>>,
    ctx: egui::Context,
}
impl Inbox {
    #[cfg(all(target_arch = "wasm32", feature = "review-tools"))]
    pub fn repaint(&self) {
        self.ctx.request_repaint();
    }
    pub fn new(ctx: egui::Context) -> Self {
        Self {
            data: Default::default(),
            ctx,
        }
    }
    pub fn snapshot(&self, view: AppSnapshot) {
        self.publish(view, false);
    }
    pub fn stopped(&self) {
        self.publish(
            AppSnapshot {
                status: "Engine stopped".into(),
                ..Default::default()
            },
            true,
        );
    }
    pub fn unavailable(&self, error: Option<String>) {
        self.snapshot(AppSnapshot {
            status: "Waiting for engine updates…".into(),
            error,
            ..Default::default()
        });
    }
    fn publish(&self, view: AppSnapshot, stopped: bool) {
        self.data.lock().unwrap().view = Some((view, stopped));
        self.ctx.request_repaint();
    }
    pub fn reply(&self, command: AppCommand, result: ControlResult) {
        let mut data = self.data.lock().unwrap();
        if data.replies.len() == 64 {
            data.replies.pop_front();
        }
        data.replies.push_back(Reply { command, result });
        drop(data);
        self.ctx.request_repaint();
    }
}

pub struct EngineConnection {
    send: Box<dyn Fn(AppCommand) -> bool>,
    inbox: Inbox,
    stopped: bool,
}
impl EngineConnection {
    pub(crate) fn new(inbox: Inbox, send: impl Fn(AppCommand) -> bool + 'static) -> Self {
        Self {
            send: Box::new(send),
            inbox,
            stopped: false,
        }
    }
    #[cfg(test)]
    pub fn detached() -> (Self, std::sync::mpsc::Receiver<AppCommand>) {
        let (tx, rx) = std::sync::mpsc::sync_channel(64);
        (
            Self::new(Inbox::new(Default::default()), move |cmd| {
                tx.try_send(cmd).is_ok()
            }),
            rx,
        )
    }
    pub fn take(&mut self) -> Option<AppSnapshot> {
        let (view, stopped) = self.inbox.data.lock().ok()?.view.take()?;
        self.stopped = stopped;
        Some(view)
    }
    pub fn is_stopped(&self) -> bool {
        self.stopped
    }
    pub(crate) fn replies(&self) -> VecDeque<Reply> {
        std::mem::take(&mut self.inbox.data.lock().unwrap().replies)
    }
    pub fn send(&self, command: AppCommand) {
        if !(self.send)(command.clone()) {
            self.inbox.reply(
                command,
                Err(ControlError::new(
                    ErrorCode::Busy,
                    "The client request queue is full or closed",
                )),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_is_available_only_after_the_adapter_confirms_a_stopped_profile() {
        let inbox = Inbox::new(Default::default());
        let mut engine = EngineConnection::new(inbox.clone(), |_| true);
        assert!(!engine.is_stopped());
        inbox.unavailable(None);
        assert_eq!(engine.take().unwrap().revision, 0);
        assert!(!engine.is_stopped());
        inbox.stopped();
        assert_eq!(engine.take().unwrap().status, "Engine stopped");
        assert!(engine.is_stopped());
        inbox.snapshot(AppSnapshot {
            revision: 1,
            ..Default::default()
        });
        assert_eq!(engine.take().unwrap().revision, 1);
        assert!(!engine.is_stopped());
    }
}

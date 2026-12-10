use super::*;
use std::sync::mpsc::{Receiver, SyncSender, channel, sync_channel};

enum Request {
    Open(String),
    Close(std::sync::mpsc::Sender<()>),
}
pub(super) struct Graphics {
    requests: SyncSender<Request>,
}
impl Graphics {
    pub fn start(profile: EngineProfile, proxy: EventLoopProxy<Event>) -> Self {
        let (tx, rx) = sync_channel(16);
        std::thread::spawn(move || worker(profile, proxy, rx));
        Self { requests: tx }
    }
    pub fn open(&self, invite: String) -> Result<()> {
        self.requests
            .try_send(Request::Open(invite))
            .map_err(|_| anyhow::anyhow!("Graphics activation is busy"))
    }
    pub fn close(&self) -> Receiver<()> {
        let (tx, rx) = channel();
        let requests = self.requests.clone();
        std::thread::spawn(move || {
            let _ = requests.send(Request::Close(tx));
        });
        rx
    }
}
fn worker(profile: EngineProfile, proxy: EventLoopProxy<Event>, rx: Receiver<Request>) {
    let mut window = None;
    while let Ok(request) = rx.recv() {
        match request {
            Request::Open(invite) => {
                if let Err(e) = open(&profile, &proxy, &mut window, invite) {
                    let _ = proxy.send_event(Event::GraphicsError(e.to_string()));
                }
            }
            Request::Close(done) => {
                if let Some(mut child) = window.take() {
                    if let Some(mut input) = child.stdin.take() {
                        let _ = writeln!(input, "{{\"close\":true}}");
                    }
                    let _ = child.wait();
                }
                let _ = done.send(());
                return;
            }
        }
    }
}
fn open(
    profile: &EngineProfile,
    proxy: &EventLoopProxy<Event>,
    window: &mut Option<Child>,
    invite: String,
) -> Result<()> {
    if let Some(child) = window
        && child.try_wait()?.is_none()
        && let Some(input) = child.stdin.as_mut()
    {
        let result = writeln!(input, "{}", serde_json::json!({"invite":invite}));
        if result.is_ok() {
            return Ok(());
        }
        if let Err(e) = result
            && e.kind() != std::io::ErrorKind::BrokenPipe
        {
            return Err(e.into());
        }
        child.wait()?;
    }
    let mut command = Command::new(std::env::current_exe()?);
    command
        .arg("--window")
        .arg("--profile")
        .arg(&profile.root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped());
    if !invite.is_empty() {
        command.arg("--invite").arg(invite);
    }
    let mut child = command.spawn()?;
    let out = child
        .stdout
        .take()
        .context("Missing graphics control pipe")?;
    let proxy = proxy.clone();
    std::thread::spawn(move || {
        for line in BufReader::new(out)
            .lines()
            .map_while(std::result::Result::ok)
        {
            match line.as_str() {
                "painted" => {
                    let _ = proxy.send_event(Event::Painted);
                }
                "quit" => {
                    let _ = proxy.send_event(Event::Quit);
                }
                _ => {}
            }
        }
    });
    *window = Some(child);
    Ok(())
}

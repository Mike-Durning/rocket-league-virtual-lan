use crate::EngineProfile;
use anyhow::{Result, ensure};
use rl_protocol::*;
use std::time::Duration;
use tokio::{
    io::{AsyncRead, AsyncWrite},
    time::{Instant, timeout},
};

pub trait EngineStream: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> EngineStream for T {}
pub type EngineChannel = Box<dyn EngineStream>;

impl EngineProfile {
    async fn connect(&self) -> Result<EngineChannel> {
        #[cfg(windows)]
        {
            Ok(Box::new(crate::windows::engine_pipe::connect(
                &self.endpoint()?,
                &self.binary,
            )?))
        }
        #[cfg(unix)]
        {
            Ok(Box::new(
                tokio::net::UnixStream::connect(self.root.join("engine.sock")).await?,
            ))
        }
    }

    pub async fn channel(&self, start: bool) -> Result<EngineChannel> {
        let deadline = Instant::now() + Duration::from_secs(12);
        let mut launched = None;
        let mut next_attempt = Instant::now();
        loop {
            match self.connect().await {
                Ok(stream) => return Ok(stream),
                Err(e) => {
                    let Some(io) = e.downcast_ref::<std::io::Error>() else {
                        return Err(e);
                    };
                    let busy = io.raw_os_error() == Some(231);
                    let absent = matches!(
                        io.kind(),
                        std::io::ErrorKind::NotFound | std::io::ErrorKind::ConnectionRefused
                    );
                    if !absent && !busy {
                        return Err(e);
                    }
                    if absent && !start {
                        return Err(ControlError::new(
                            ErrorCode::Stopped,
                            "The profile engine is stopped",
                        )
                        .into());
                    }
                    if start && absent && launched.is_none() && Instant::now() >= next_attempt {
                        launched = Some(self.spawn()?);
                        next_attempt = Instant::now() + Duration::from_millis(400);
                    }
                }
            }
            if let Some(process) = &mut launched
                && let Some(exit) = process.try_wait()?
            {
                ensure!(
                    exit.success(),
                    "Engine startup failed ({exit}). Inspect the selected profile's logs/engine.log"
                );
                // A contender can exit successfully while the previous engine still owns its lock.
                launched = None;
            }
            ensure!(
                Instant::now() < deadline,
                "Timed out waiting for the profile engine"
            );
            tokio::time::sleep(Duration::from_millis(40)).await;
        }
    }

    pub async fn invoke(&self, request: ControlRequest) -> Result<ControlReply> {
        let start = matches!(request.command, AppCommand::Start);
        let allow_launch = !request.command.passive();
        let deadline = Instant::now() + Duration::from_secs(18);
        loop {
            match self.exchange(request.clone(), allow_launch).await {
                Ok(reply)
                    if start && reply.result.as_ref().is_ok_and(|v| v["draining"] == true) => {}
                Err(error)
                    if start
                        && error
                            .downcast_ref::<std::io::Error>()
                            .is_some_and(disconnected) => {}
                other => return other,
            }
            ensure!(
                Instant::now() < deadline,
                "The previous engine is still draining accepted jobs"
            );
            tokio::time::sleep(Duration::from_millis(80)).await;
        }
    }

    pub async fn invoke_attached(&self, request: ControlRequest) -> Result<ControlReply> {
        self.exchange(request, false).await
    }

    async fn exchange(&self, request: ControlRequest, allow_launch: bool) -> Result<ControlReply> {
        let mut stream = self.channel(allow_launch).await?;
        let reply: ControlReply = timeout(Duration::from_secs(15), async {
            write_message(&mut stream, &ControlMessage::Call(request)).await?;
            read_bounded(&mut stream, MAX_SNAPSHOT_BYTES).await
        })
        .await??;
        ensure!(
            reply.version == CONTROL_VERSION,
            "Incompatible local engine API"
        );
        Ok(reply)
    }

    pub async fn call(&self, command: AppCommand, request_id: uuid::Uuid) -> ControlResult {
        let status = matches!(command, AppCommand::Status);
        match self
            .invoke(ControlRequest {
                version: CONTROL_VERSION,
                request_id,
                command,
            })
            .await
        {
            Ok(reply) => reply.result,
            Err(error) => {
                let error = error
                    .downcast_ref::<ControlError>()
                    .cloned()
                    .unwrap_or_else(|| {
                        ControlError::new(ErrorCode::Internal, format!("{error:#}"))
                    });
                if status && error.code == ErrorCode::Stopped {
                    Ok(serde_json::json!({"running":false}))
                } else {
                    Err(error)
                }
            }
        }
    }

    pub async fn subscribe(&self) -> Result<EngineChannel> {
        self.observe(true).await
    }

    /// A passive tray observer can follow changes without preventing on-demand idle exit.
    pub async fn observe(&self, keep_alive: bool) -> Result<EngineChannel> {
        let mut stream = self.channel(false).await?;
        write_message(
            &mut stream,
            &ControlMessage::Subscribe {
                version: CONTROL_VERSION,
                keep_alive,
            },
        )
        .await?;
        Ok(stream)
    }
}

fn disconnected(error: &std::io::Error) -> bool {
    use std::io::ErrorKind::{
        BrokenPipe, ConnectionAborted, ConnectionReset, NotConnected, UnexpectedEof,
    };
    matches!(
        error.kind(),
        BrokenPipe | ConnectionAborted | ConnectionReset | NotConnected | UnexpectedEof
    ) || matches!(error.raw_os_error(), Some(232 | 233))
}

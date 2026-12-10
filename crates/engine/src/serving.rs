use crate::control::Access;
use anyhow::Result;
use rl_platform::EngineProfile;
use rl_protocol::*;
use std::{sync::Arc, time::Duration};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite},
    sync::Semaphore,
    task::JoinSet,
    time::timeout,
};
use tokio_util::sync::CancellationToken;

pub(crate) async fn serve(
    profile: EngineProfile,
    api: Arc<Access>,
    finish: CancellationToken,
) -> Result<()> {
    #[cfg(windows)]
    let name = profile.endpoint()?;
    #[cfg(windows)]
    let mut listener = rl_platform::engine_listener(&name, true)?;
    #[cfg(unix)]
    let listener = {
        use std::os::unix::fs::PermissionsExt;
        let path = profile.root.join("engine.sock");
        if path.exists() {
            std::fs::remove_file(&path)?;
        }
        let listener = tokio::net::UnixListener::bind(&path)?;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
        listener
    };
    #[cfg(windows)]
    let graphics = profile.binary.with_file_name("rl-desktop.exe");
    let mut peers = JoinSet::new();
    let subscriptions = Arc::new(Semaphore::new(16));
    loop {
        tokio::select! {
            _ = finish.cancelled() => break,
            _ = peers.join_next(), if !peers.is_empty() => (),
            result = async {
                #[cfg(windows)]
                {
                    listener.connect().await?;
                    let next = rl_platform::engine_listener(&name, false)?;
                    Ok::<_, anyhow::Error>(std::mem::replace(&mut listener, next))
                }
                #[cfg(unix)]
                { Ok::<_, anyhow::Error>(listener.accept().await?.0) }
            }, if peers.len() < 64 => {
                let stream = result?;
                #[cfg(windows)]
                let native_graphics=rl_platform::is_graphics_client(&stream,&graphics);
                #[cfg(not(windows))]
                let native_graphics=false;
                let (api, finish, subscriptions) = (api.clone(), finish.clone(), subscriptions.clone());
                peers.spawn(async move {
                    if let Err(e) = handle(stream, api, subscriptions, finish, native_graphics).await {
                        tracing::debug!(error=%e, "Local client disconnected");
                    }
                });
            }
        }
    }
    drop(listener);
    let _ = timeout(Duration::from_secs(3), async {
        while peers.join_next().await.is_some() {}
    })
    .await;
    Ok(())
}

async fn handle<S: AsyncRead + AsyncWrite + Unpin>(
    mut stream: S,
    api: Arc<Access>,
    slots: Arc<Semaphore>,
    finish: CancellationToken,
    native_graphics: bool,
) -> Result<()> {
    let mut client = Some(api.activity.hold());
    let message: ControlMessage =
        timeout(Duration::from_secs(3), read_message(&mut stream)).await??;
    match message {
        ControlMessage::Call(call)
            if matches!(call.command, AppCommand::SetPlacement { .. }) && !native_graphics =>
        {
            send(
                &mut stream,
                Err(ControlError::new(
                    ErrorCode::Forbidden,
                    "Only the native graphics client saves window placement",
                )),
            )
            .await
        }
        ControlMessage::Call(call) => send(&mut stream, api.call(call).await).await,
        ControlMessage::Subscribe {
            version,
            keep_alive,
        } => {
            if !keep_alive {
                drop(client.take());
            }
            if version != CONTROL_VERSION {
                return send(
                    &mut stream,
                    Err(ControlError::new(
                        ErrorCode::Incompatible,
                        "Subscription API mismatch",
                    )),
                )
                .await;
            }
            let Ok(_slot) = slots.try_acquire_owned() else {
                return send(
                    &mut stream,
                    Err(ControlError::new(
                        ErrorCode::Busy,
                        "Subscription limit reached",
                    )),
                )
                .await;
            };
            let mut views = api.views.clone();
            loop {
                let value = serde_json::to_value(&*views.borrow_and_update())?;
                send(&mut stream, Ok(value)).await?;
                tokio::select! {
                    _ = finish.cancelled() => return Ok(()),
                    _ = stream.read_u8() => return Ok(()),
                    changed = views.changed() => if changed.is_err() { return Ok(()); },
                }
            }
        }
    }
}

async fn send<S: AsyncWrite + Unpin>(stream: &mut S, result: ControlResult) -> Result<()> {
    timeout(
        Duration::from_secs(3),
        write_bounded(
            stream,
            &ControlReply {
                version: CONTROL_VERSION,
                result,
            },
            MAX_SNAPSHOT_BYTES,
        ),
    )
    .await?
}

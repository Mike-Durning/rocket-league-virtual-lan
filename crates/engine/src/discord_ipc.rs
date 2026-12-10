use crate::discord::Presence;
use anyhow::{Result, ensure};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    sync::{mpsc, watch},
};
#[cfg(windows)]
pub(crate) async fn connected(
    updates: &mut watch::Receiver<Option<Presence>>,
    initial: Presence,
) -> Result<()> {
    use tokio::net::windows::named_pipe::ClientOptions;
    let pipe = (0..10)
        .find_map(|n| {
            ClientOptions::new()
                .open(format!(r"\\?\pipe\discord-ipc-{n}"))
                .ok()
        })
        .ok_or_else(|| anyhow::anyhow!("Discord is not running"))?;
    let (mut read, mut write) = tokio::io::split(pipe);
    send(
        &mut write,
        0,
        serde_json::json!({"v":1,"client_id":initial.client_id}),
    )
    .await?;
    tokio::time::timeout(std::time::Duration::from_secs(3), receive(&mut read)).await??;
    activity(&mut write, initial.activity).await?;
    let (tx, mut incoming) = mpsc::channel(8);
    let reader = tokio::spawn(async move {
        while let Ok(frame) = receive(&mut read).await {
            if tx.send(frame).await.is_err() {
                break;
            }
        }
    });
    struct Reader(tokio::task::JoinHandle<()>);
    impl Drop for Reader {
        fn drop(&mut self) {
            self.0.abort();
        }
    }
    let _reader = Reader(reader);
    loop {
        tokio::select! {
            changed=updates.changed()=>{
                changed?;
                let next=updates.borrow_and_update().clone();
                let Some(next)=next else{activity(&mut write,None).await?;break;};
                if next.client_id!=initial.client_id{break;}
                activity(&mut write,next.activity).await?;
            },
            frame=incoming.recv()=>{
                match frame {Some((3,payload))=>send(&mut write,4,payload).await?,Some((2,_))|None=>break,_=>{}}
            }
        }
    }
    Ok(())
}
async fn activity<W: AsyncWrite + Unpin>(
    pipe: &mut W,
    value: Option<serde_json::Value>,
) -> Result<()> {
    send(pipe,1,serde_json::json!({"cmd":"SET_ACTIVITY","args":{"pid":std::process::id(),"activity":value},"nonce":uuid::Uuid::new_v4().to_string()})).await
}
async fn send<W: AsyncWrite + Unpin>(
    pipe: &mut W,
    opcode: u32,
    value: serde_json::Value,
) -> Result<()> {
    let bytes = serde_json::to_vec(&value)?;
    ensure!(bytes.len() <= 64 * 1024, "Discord IPC payload too large");
    pipe.write_u32_le(opcode).await?;
    pipe.write_u32_le(bytes.len() as u32).await?;
    pipe.write_all(&bytes).await?;
    pipe.flush().await?;
    Ok(())
}
async fn receive<R: AsyncRead + Unpin>(pipe: &mut R) -> Result<(u32, serde_json::Value)> {
    let opcode = pipe.read_u32_le().await?;
    let size = pipe.read_u32_le().await? as usize;
    ensure!(size <= 64 * 1024, "Discord IPC payload too large");
    let mut bytes = vec![0; size];
    pipe.read_exact(&mut bytes).await?;
    Ok((opcode, serde_json::from_slice(&bytes)?))
}
#[cfg(not(windows))]
pub(crate) async fn connected(
    _: &mut watch::Receiver<Option<Presence>>,
    _: Presence,
) -> Result<()> {
    Ok(())
}

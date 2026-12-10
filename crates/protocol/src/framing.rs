use crate::MAX_CONTROL_BYTES;
use anyhow::{Result, ensure};
use serde::{Serialize, de::DeserializeOwned};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

pub async fn write_message<W: AsyncWrite + Unpin, T: Serialize>(
    writer: &mut W,
    value: &T,
) -> Result<()> {
    write_bounded(writer, value, MAX_CONTROL_BYTES).await
}
pub async fn write_bounded<W: AsyncWrite + Unpin, T: Serialize>(
    writer: &mut W,
    value: &T,
    limit: usize,
) -> Result<()> {
    let bytes = serde_json::to_vec(value)?;
    ensure!(bytes.len() <= limit, "Control message exceeds limit");
    writer.write_u32(bytes.len() as u32).await?;
    writer.write_all(&bytes).await?;
    writer.flush().await?;
    Ok(())
}
pub async fn read_message<R: AsyncRead + Unpin, T: DeserializeOwned>(reader: &mut R) -> Result<T> {
    read_bounded(reader, MAX_CONTROL_BYTES).await
}
pub async fn read_bounded<R: AsyncRead + Unpin, T: DeserializeOwned>(
    reader: &mut R,
    limit: usize,
) -> Result<T> {
    let size = reader.read_u32().await? as usize;
    ensure!(size > 0 && size <= limit, "Control message size rejected");
    let mut bytes = vec![0; size];
    reader.read_exact(&mut bytes).await?;
    Ok(serde_json::from_slice(&bytes)?)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn rejects_unbounded_allocations() {
        let (mut a, mut b) = tokio::io::duplex(32);
        a.write_u32(u32::MAX).await.unwrap();
        assert!(read_message::<_, String>(&mut b).await.is_err());
    }
}

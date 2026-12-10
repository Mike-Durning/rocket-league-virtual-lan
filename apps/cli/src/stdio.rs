use anyhow::{Result, ensure};
use tokio::io::{AsyncBufRead, AsyncBufReadExt};

/// Read newline-delimited UTF-8 frames without allowing an unbounded line allocation.
pub(crate) async fn frame(reader: &mut (impl AsyncBufRead + Unpin)) -> Result<Option<Vec<u8>>> {
    let mut bytes = Vec::new();
    loop {
        let buf = reader.fill_buf().await?;
        if buf.is_empty() {
            return Ok((!bytes.is_empty()).then_some(bytes));
        }
        let newline = buf.iter().position(|b| *b == b'\n');
        let size = newline.unwrap_or(buf.len());
        ensure!(
            bytes.len() + size <= 1024 * 1024,
            "MCP request exceeds 1 MiB"
        );
        bytes.extend_from_slice(&buf[..size]);
        reader.consume(size + usize::from(newline.is_some()));
        if newline.is_some() {
            return Ok(Some(bytes));
        }
    }
}

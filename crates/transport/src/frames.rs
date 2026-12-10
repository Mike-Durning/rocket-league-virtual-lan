use anyhow::{Result, ensure};
use bytes::{BufMut, Bytes, BytesMut};
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};
const HEADER: usize = 12;
const MAX_FRAME: usize = 1514;
const MAX_PARTIAL: usize = 64;
struct Partial {
    created: Instant,
    data: Vec<u8>,
    seen: Vec<bool>,
    remaining: usize,
}
#[derive(Default)]
pub struct FrameAssembler {
    partial: HashMap<u32, Partial>,
    pub dropped: u64,
}
pub fn fragment_frame(id: u32, frame: &[u8], mtu: usize) -> Result<Vec<Bytes>> {
    ensure!(
        (14..=MAX_FRAME).contains(&frame.len()) && mtu > HEADER,
        "Invalid Ethernet frame or datagram limit"
    );
    let chunk = mtu - HEADER;
    let mut out = Vec::with_capacity(frame.len().div_ceil(chunk));
    for (i, data) in frame.chunks(chunk).enumerate() {
        let mut b = BytesMut::with_capacity(HEADER + data.len());
        b.extend_from_slice(b"RL\x01\0");
        b.put_u32(id);
        b.put_u16((i * chunk) as u16);
        b.put_u16(frame.len() as u16);
        b.extend_from_slice(data);
        out.push(b.freeze());
    }
    Ok(out)
}
impl FrameAssembler {
    pub fn push(&mut self, bytes: &[u8]) -> Option<Bytes> {
        let now = Instant::now();
        let before = self.partial.len();
        self.partial
            .retain(|_, p| now.duration_since(p.created) < Duration::from_millis(100));
        self.dropped += (before - self.partial.len()) as u64;
        if bytes.len() <= HEADER || &bytes[..4] != b"RL\x01\0" {
            self.dropped += 1;
            return None;
        }
        let id = u32::from_be_bytes(bytes[4..8].try_into().ok()?);
        let offset = u16::from_be_bytes(bytes[8..10].try_into().ok()?) as usize;
        let total = u16::from_be_bytes(bytes[10..12].try_into().ok()?) as usize;
        let data = &bytes[HEADER..];
        if !(14..=MAX_FRAME).contains(&total)
            || offset.checked_add(data.len()).is_none_or(|n| n > total)
        {
            self.dropped += 1;
            return None;
        }
        if offset == 0 && data.len() == total {
            self.partial.remove(&id);
            return Some(Bytes::copy_from_slice(data));
        }
        if !self.partial.contains_key(&id) && self.partial.len() >= MAX_PARTIAL {
            self.dropped += 1;
            return None;
        }
        let p = self.partial.entry(id).or_insert_with(|| Partial {
            created: now,
            data: vec![0; total],
            seen: vec![false; total],
            remaining: total,
        });
        if p.data.len() != total {
            self.partial.remove(&id);
            self.dropped += 1;
            return None;
        }
        for (i, b) in data.iter().enumerate() {
            let n = offset + i;
            if p.seen[n] && p.data[n] != *b {
                self.partial.remove(&id);
                self.dropped += 1;
                return None;
            }
            if !p.seen[n] {
                p.remaining -= 1;
                p.seen[n] = true;
                p.data[n] = *b;
            }
        }
        if p.remaining == 0 {
            return self.partial.remove(&id).map(|p| Bytes::from(p.data));
        }
        None
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fragments_reorder_and_duplicates() {
        let frame = vec![42; 1514];
        let chunks = fragment_frame(7, &frame, 400).unwrap();
        let mut a = FrameAssembler::default();
        assert!(a.push(&chunks[2]).is_none());
        assert!(a.push(&chunks[2]).is_none());
        let mut result = None;
        for (i, c) in chunks.iter().enumerate().rev() {
            if i != 2 {
                result = a.push(c).or(result);
            }
        }
        assert_eq!(result.unwrap().as_ref(), frame);
        assert!(a.partial.is_empty());
    }
    #[test]
    fn reassembly_memory_is_bounded() {
        let mut a = FrameAssembler::default();
        for id in 0..1000 {
            a.push(&fragment_frame(id, &[0; 1514], 400).unwrap()[0]);
        }
        assert_eq!(a.partial.len(), MAX_PARTIAL);
        assert!(a.dropped > 0);
    }
    #[test]
    fn rejects_bad_offsets_and_oversized_frames() {
        assert!(fragment_frame(1, &[0; 1600], 1200).is_err());
        let mut chunk = fragment_frame(1, &[0; 14], 1200).unwrap()[0].to_vec();
        chunk[8..10].copy_from_slice(&200u16.to_be_bytes());
        assert!(FrameAssembler::default().push(&chunk).is_none());
    }
}

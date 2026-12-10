use super::native::*;
use anyhow::{Result, ensure};
use std::{
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    ptr,
    sync::{Arc, mpsc},
};
pub struct TapDevice {
    port: Arc<OwnedHandle>,
    commands: mpsc::SyncSender<Vec<u8>>,
    pub frames: tokio::sync::mpsc::Receiver<Vec<u8>>,
}
impl TapDevice {
    /// The authenticated broker must have duplicated this unique handle into this process.
    pub fn from_broker(raw: u64) -> Result<Self> {
        ensure!(raw != 0 && raw != u64::MAX, "Invalid adapter handle");
        // SAFETY: The broker transfers a uniquely owned handle in this process.
        let file = unsafe { OwnedHandle::from_raw_handle(raw as Handle) };
        // SAFETY: Associate the valid overlapped TAP handle with a new IOCP.
        let raw_port =
            unsafe { CreateIoCompletionPort(file.as_raw_handle(), ptr::null_mut(), 1, 1) };
        if raw_port.is_null() {
            return Err(error());
        }
        // SAFETY: Take ownership once. Sharing keeps the port alive across worker/producer races.
        let port = Arc::new(unsafe { OwnedHandle::from_raw_handle(raw_port) });
        let worker_port = port.clone();
        let (tx, rx) = mpsc::sync_channel(256);
        let (frames, receiver) = tokio::sync::mpsc::channel(256);
        std::thread::Builder::new()
            .name("tap-iocp".into())
            .spawn(move || {
                // SAFETY: Only this worker owns outstanding buffers and OVERLAPPED structures.
                unsafe {
                    worker(file, worker_port, rx, frames);
                }
            })?;
        Ok(Self {
            port,
            commands: tx,
            frames: receiver,
        })
    }
    pub fn write_frame(&self, frame: &[u8]) -> bool {
        if self.commands.try_send(frame.to_vec()).is_err() {
            return false;
        }
        // SAFETY: Our Arc keeps the completion port valid throughout this call.
        unsafe { PostQueuedCompletionStatus(self.port.as_raw_handle(), 0, 2, ptr::null()) != 0 }
    }
}
impl Drop for TapDevice {
    fn drop(&mut self) {
        // SAFETY: Signal shutdown; the worker cancels and drains all I/O before dropping buffers.
        unsafe {
            PostQueuedCompletionStatus(self.port.as_raw_handle(), 0, 3, ptr::null());
        }
    }
}
unsafe fn worker(
    file: OwnedHandle,
    port: Arc<OwnedHandle>,
    commands: mpsc::Receiver<Vec<u8>>,
    frames: tokio::sync::mpsc::Sender<Vec<u8>>,
) {
    let handle = file.as_raw_handle();
    let port = port.as_raw_handle();
    let mut read = Box::new(Overlapped::default());
    let mut write = Box::new(Overlapped::default());
    let mut buffer = vec![0u8; 1514];
    let mut outgoing: Option<Vec<u8>> = None;
    // SAFETY: Buffers and boxed OVERLAPPED structures stay stable until all completions drain.
    unsafe {
        let mut read_pending = ReadFile(
            handle,
            buffer.as_mut_ptr(),
            1514,
            ptr::null_mut(),
            &mut *read,
        ) != 0
            || GetLastError() == 997;
        let mut stopping = !read_pending;
        loop {
            if stopping && !read_pending && outgoing.is_none() {
                break;
            }
            let (mut len, mut key, mut operation) = (0, 0, ptr::null_mut());
            let ok = GetQueuedCompletionStatus(port, &mut len, &mut key, &mut operation, u32::MAX);
            if key == 3 {
                stopping = true;
                CancelIoEx(handle, ptr::null());
            } else if std::ptr::eq(operation, &*read) {
                read_pending = false;
                if ok != 0 && len > 0 && len <= 1514 {
                    let _ = frames.try_send(buffer[..len as usize].to_vec());
                }
                if !stopping {
                    *read = Overlapped::default();
                    read_pending = ReadFile(
                        handle,
                        buffer.as_mut_ptr(),
                        1514,
                        ptr::null_mut(),
                        &mut *read,
                    ) != 0
                        || GetLastError() == 997;
                    if !read_pending {
                        stopping = true;
                        CancelIoEx(handle, ptr::null());
                    }
                }
            } else if std::ptr::eq(operation, &*write) {
                outgoing = None;
            }
            if !stopping
                && outgoing.is_none()
                && let Ok(frame) = commands.try_recv()
            {
                *write = Overlapped::default();
                outgoing = Some(frame);
                let b = outgoing.as_ref().unwrap();
                if WriteFile(
                    handle,
                    b.as_ptr(),
                    b.len() as u32,
                    ptr::null_mut(),
                    &mut *write,
                ) == 0
                    && GetLastError() != 997
                {
                    outgoing = None;
                    stopping = true;
                    CancelIoEx(handle, ptr::null());
                }
            }
            if !read_pending && !stopping {
                stopping = true;
                CancelIoEx(handle, ptr::null());
            }
        }
    }
}

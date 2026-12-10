use super::native::*;
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs::File,
    io::{Read, Write},
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    ptr,
    time::Duration,
};

#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum DesktopSignal {
    Open { invite: String },
    BrowserStart,
    EnsureRunning,
    Exit,
    QuitIfIdle,
}

pub struct DesktopInstance {
    _mutex: OwnedHandle,
    pipe: File,
}
fn names(key: &str) -> Result<(String, String)> {
    ensure!(
        key.len() == 64 && key.bytes().all(|b| b.is_ascii_hexdigit()),
        "Invalid desktop profile"
    );
    let suffix = format!(
        "RLLanCompanion.Desktop.{}.{key}",
        super::security::current_sid()?
    );
    Ok((format!(r"Local\{suffix}"), format!(r"\\.\pipe\{suffix}")))
}
impl DesktopInstance {
    pub fn acquire_scoped(key: &str, signal: DesktopSignal) -> Result<Option<Self>> {
        let (mutex, name) = names(key)?;
        // SAFETY: Windows copies the name and returns one owned mutex handle.
        let raw = unsafe { CreateMutexW(ptr::null(), 0, wide(&mutex).as_ptr()) };
        ensure!(!raw.is_null(), "Cannot establish desktop instance");
        // SAFETY: Read last error immediately after CreateMutex and adopt once.
        let (existing, mutex) =
            unsafe { (GetLastError() == 183, OwnedHandle::from_raw_handle(raw)) };
        if existing {
            for _ in 0..30 {
                let desktop = std::env::current_exe()?.with_file_name("rl-desktop.exe");
                if send(&name, &signal, &[&desktop])? {
                    return Ok(None);
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            anyhow::bail!("The existing desktop is starting or closing");
        }
        // SAFETY: Local-only inbound pipe. Its sole handle belongs to this desktop.
        let pipe = unsafe {
            CreateNamedPipeW(
                wide(&name).as_ptr(),
                1 | 0x80000,
                8,
                1,
                0,
                16384,
                1000,
                ptr::null(),
            )
        };
        ensure!(pipe as isize != -1, "Cannot create desktop activation pipe");
        // SAFETY: Transfer ownership to File exactly once.
        Ok(Some(Self {
            _mutex: mutex,
            // SAFETY: The successful CreateNamedPipeW call transferred this single owned handle.
            pipe: unsafe { File::from_raw_handle(pipe) },
        }))
    }
    pub fn notify(key: &str, signal: DesktopSignal) -> Result<bool> {
        let desktop = std::env::current_exe()?.with_file_name("rl-desktop.exe");
        send(&names(key)?.1, &signal, &[&desktop])
    }
    pub fn quit_for_update(key: &str, desktops: &[&std::path::Path]) -> Result<()> {
        let (_, name) = names(key)?;
        send(&name, &DesktopSignal::QuitIfIdle, desktops)?;
        Ok(())
    }
    pub fn listen(self, callback: impl Fn(DesktopSignal) + Send + 'static) {
        std::thread::spawn(move || {
            let Self { _mutex, mut pipe } = self;
            loop {
                // SAFETY: The synchronous server pipe is open for the whole loop.
                let connected = unsafe {
                    ConnectNamedPipe(pipe.as_raw_handle(), ptr::null_mut()) != 0
                        || GetLastError() == 535
                };
                if connected && let Ok(message) = read(&mut pipe) {
                    callback(message)
                }
                // SAFETY: This server owns the pipe instance.
                unsafe {
                    DisconnectNamedPipe(pipe.as_raw_handle());
                }
            }
        });
    }
}
fn read(pipe: &mut File) -> Result<DesktopSignal> {
    let mut size = [0; 4];
    pipe.read_exact(&mut size)?;
    let size = u32::from_le_bytes(size) as usize;
    ensure!(
        size <= 16384,
        "Desktop request exceeds the activation limit"
    );
    let mut data = vec![0; size];
    pipe.read_exact(&mut data)?;
    Ok(serde_json::from_slice(&data)?)
}
fn send(name: &str, signal: &DesktopSignal, desktops: &[&std::path::Path]) -> Result<bool> {
    let mut attempt = File::options().write(true).open(name);
    if matches!(signal, DesktopSignal::QuitIfIdle) {
        for _ in 0..30 {
            if !attempt
                .as_ref()
                .is_err_and(|e| e.raw_os_error() == Some(231))
            {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
            attempt = File::options().write(true).open(name);
        }
    }
    let mut pipe = match attempt {
        Ok(pipe) => pipe,
        Err(e)
            if e.kind() == std::io::ErrorKind::NotFound
                || (!matches!(signal, DesktopSignal::QuitIfIdle)
                    && e.raw_os_error() == Some(231)) =>
        {
            return Ok(false);
        }
        Err(e) => return Err(e.into()),
    };
    let mut pid = 0;
    // SAFETY: The activation channel pins the queried server endpoint.
    unsafe {
        ensure!(
            GetNamedPipeServerProcessId(pipe.as_raw_handle(), &mut pid) != 0,
            "Cannot verify the existing desktop"
        );
    }
    ensure!(
        desktops
            .iter()
            .any(|path| super::engine_pipe::verify_image(pid, path).is_ok()),
        "The profile desktop belongs to a different build"
    );
    let exiting = if matches!(signal, DesktopSignal::Exit | DesktopSignal::QuitIfIdle) {
        // SAFETY: Keep a synchronization-only handle to this verified server before sending Exit.
        let handle = unsafe { OpenProcess(0x0010_0000, 0, pid) };
        ensure!(!handle.is_null(), "Cannot observe the closing desktop");
        // SAFETY: The successful OpenProcess call returned a single owned process handle.
        Some(unsafe { OwnedHandle::from_raw_handle(handle) })
    } else {
        None
    };
    let bytes = serde_json::to_vec(signal)?;
    ensure!(
        bytes.len() <= 16384,
        "Desktop request exceeds the activation limit"
    );
    pipe.write_all(&(bytes.len() as u32).to_le_bytes())?;
    pipe.write_all(&bytes)?;
    drop(pipe);
    if let Some(process) = exiting {
        use windows::Win32::{
            Foundation::{HANDLE, WAIT_OBJECT_0},
            System::Threading::WaitForSingleObject,
        };
        // SAFETY: This owned handle stays open while waiting for the authenticated shell to exit.
        let exit = unsafe { WaitForSingleObject(HANDLE(process.as_raw_handle()), 30_000) };
        ensure!(
            exit == WAIT_OBJECT_0,
            "The desktop is busy. Close Rocket League, leave the room and finish pending jobs before applying the update."
        );
    }
    Ok(true)
}

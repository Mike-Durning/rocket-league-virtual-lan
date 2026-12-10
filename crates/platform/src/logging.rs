use std::{
    fs::{File, OpenOptions},
    io::{self, Write},
    path::PathBuf,
    sync::{Arc, Mutex},
};
#[derive(Clone)]
pub struct BoundedLog(Arc<Mutex<Log>>);
struct Log {
    file: Option<File>,
    path: PathBuf,
    size: u64,
}
impl BoundedLog {
    pub fn open(path: PathBuf) -> io::Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let file = OpenOptions::new().create(true).append(true).open(&path)?;
        let size = file.metadata()?.len();
        Ok(Self(Arc::new(Mutex::new(Log {
            file: Some(file),
            path,
            size,
        }))))
    }
}
impl Write for BoundedLog {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let mut log = self
            .0
            .lock()
            .map_err(|_| io::Error::other("Log lock poisoned"))?;
        if log.size + bytes.len() as u64 > 2 * 1024 * 1024 {
            log.file.take();
            let previous = log.path.with_extension("previous.log");
            let _ = std::fs::remove_file(&previous);
            std::fs::rename(&log.path, &previous)?;
            log.file = Some(
                OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&log.path)?,
            );
            log.size = 0;
        }
        let bytes = &bytes[..bytes.len().min(64 * 1024)];
        log.file
            .as_mut()
            .ok_or_else(|| io::Error::other("Log unavailable"))?
            .write_all(bytes)?;
        log.size += bytes.len() as u64;
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        if let Ok(mut log) = self.0.lock()
            && let Some(file) = log.file.as_mut()
        {
            file.flush()?;
        }
        Ok(())
    }
}

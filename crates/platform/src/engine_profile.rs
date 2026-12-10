use anyhow::{Context, Result, ensure};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    path::{Path, PathBuf},
};

/// A profile directory owns exactly one map cache, identity, job store and engine lock.
#[derive(Clone, Debug)]
pub struct EngineProfile {
    pub root: PathBuf,
    pub binary: PathBuf,
}

impl EngineProfile {
    pub fn resolve(root: Option<&Path>) -> Result<Self> {
        let root = match root {
            Some(root) => std::path::absolute(root)?,
            None => directories::BaseDirs::new()
                .context("No user data directory")?
                .data_local_dir()
                .join("RLLanCompanion"),
        };
        let executable = std::env::current_exe()?;
        let directory = executable
            .parent()
            .context("Missing executable directory")?;
        #[cfg(windows)]
        let registered = crate::windows::protected_client_directory(directory)?;
        #[cfg(windows)]
        let directory = registered.as_deref().unwrap_or(directory);
        let binary = directory.join(format!("rl-engine{}", std::env::consts::EXE_SUFFIX));
        Ok(Self { root, binary })
    }

    /// Both racing child processes may arrive here. Only the winner opens profile state.
    pub fn acquire(&self) -> Result<Option<File>> {
        std::fs::create_dir_all(&self.root)?;
        let lock = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.root.join("engine.lock"))?;
        match lock.try_lock() {
            Ok(()) => Ok(Some(lock)),
            Err(std::fs::TryLockError::WouldBlock) => Ok(None),
            Err(std::fs::TryLockError::Error(e)) => Err(e.into()),
        }
    }

    pub fn key(&self) -> Result<String> {
        let canonical = self.root.canonicalize()?;
        let path = canonical.to_str().context("Profile path is not Unicode")?;
        #[cfg(windows)]
        let path = path.to_lowercase();
        Ok(hex::encode(Sha256::digest(path.as_bytes())))
    }

    #[cfg(windows)]
    pub fn endpoint(&self) -> Result<String> {
        crate::windows::engine_pipe::endpoint(&self.key()?)
    }

    #[cfg(windows)]
    pub(crate) fn spawn(&self) -> Result<crate::windows::engine_launch::EngineProcess> {
        ensure!(
            self.binary.is_file(),
            "Build or install the companion engine alongside the client"
        );
        crate::windows::engine_launch::spawn(&self.binary, &self.root)
    }

    #[cfg(unix)]
    pub(crate) fn spawn(&self) -> Result<std::process::Child> {
        use std::{
            os::unix::process::CommandExt,
            process::{Command, Stdio},
        };
        ensure!(
            self.binary.is_file(),
            "Build or install the companion engine alongside the client"
        );
        Ok(Command::new(&self.binary)
            .arg("--profile")
            .arg(&self.root)
            .process_group(0)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?)
    }
}

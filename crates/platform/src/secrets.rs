use anyhow::{Result, ensure};
use std::path::Path;
pub fn load_seed(path: &Path) -> Result<[u8; 32]> {
    rl_maps::reject_reparse(path)?;
    if path.exists() {
        return read_seed(path);
    }
    #[cfg(windows)]
    let seed = crate::windows::security::random_seed()?;
    #[cfg(not(windows))]
    let seed = {
        use std::io::Read;
        let mut s = [0; 32];
        std::fs::File::open("/dev/urandom")?.read_exact(&mut s)?;
        s
    };
    #[cfg(windows)]
    let stored = crate::windows::security::protect(&seed)?;
    #[cfg(not(windows))]
    let stored = seed.to_vec();
    let parent = path
        .parent()
        .ok_or_else(|| anyhow::anyhow!("Identity path has no parent"))?;
    std::fs::create_dir_all(parent)?;
    match crate::write_private_file(path, &stored) {
        Ok(()) => Ok(seed),
        Err(error)
            if error
                .downcast_ref::<std::io::Error>()
                .is_some_and(|e| e.kind() == std::io::ErrorKind::AlreadyExists) =>
        {
            read_seed(path)
        }
        Err(error) => Err(error),
    }
}

fn read_seed(path: &Path) -> Result<[u8; 32]> {
    use std::io::Read;
    let mut stored = Vec::new();
    std::fs::File::open(path)?
        .take(16_385)
        .read_to_end(&mut stored)?;
    ensure!(stored.len() <= 16_384, "Invalid stored key size");
    #[cfg(windows)]
    let stored = crate::windows::security::unprotect(&stored)?;
    ensure!(stored.len() == 32, "Invalid identity key");
    Ok(stored.try_into().unwrap())
}

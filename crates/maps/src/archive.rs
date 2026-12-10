use anyhow::{Result, ensure};
use rl_protocol::{MAX_MAP_BYTES, MAX_MAP_FILES, safe_relative};
use std::{
    fs,
    io::{self, Read},
    path::Path,
};

pub fn extract_map_zip(source: &Path, destination: &Path) -> Result<()> {
    fs::create_dir_all(destination)?;
    let mut archive = zip::ZipArchive::new(fs::File::open(source)?)?;
    ensure!(
        archive.len() <= MAX_MAP_FILES,
        "Archive contains too many entries"
    );
    let mut total = 0u64;
    let mut names = std::collections::HashSet::new();
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        let name = entry.name().trim_end_matches('/').to_string();
        safe_relative(&name)?;
        ensure!(
            entry.unix_mode().is_none_or(|m| m & 0o170000 != 0o120000),
            "Archive symlink rejected"
        );
        ensure!(
            names.insert(name.to_ascii_lowercase()),
            "Archive path collision"
        );
        if entry.is_dir() {
            continue;
        }
        let lower = name.to_ascii_lowercase();
        if !(lower.ends_with(".udk") || lower.ends_with(".upk")) {
            continue;
        }
        total = total
            .checked_add(entry.size())
            .ok_or_else(|| anyhow::anyhow!("Archive size overflow"))?;
        ensure!(total <= MAX_MAP_BYTES, "Archive expands beyond 4 GiB");
        let target = destination.join(&name);
        fs::create_dir_all(target.parent().unwrap())?;
        let mut output = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(target)?;
        let declared = entry.size();
        let written = io::copy(
            &mut io::Read::by_ref(&mut entry).take(declared + 1),
            &mut output,
        )?;
        ensure!(
            written == declared,
            "Archive entry size differs from declaration"
        );
        output.sync_all()?;
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn zip_slip_is_rejected_without_external_write() {
        use std::io::Write;
        let temp = tempfile::tempdir().unwrap();
        let zip_path = temp.path().join("bad.zip");
        let mut z = zip::ZipWriter::new(fs::File::create(&zip_path).unwrap());
        z.start_file("../escape.upk", zip::write::SimpleFileOptions::default())
            .unwrap();
        z.write_all(b"bad").unwrap();
        z.finish().unwrap();
        assert!(extract_map_zip(&zip_path, &temp.path().join("stage")).is_err());
        assert!(!temp.path().join("escape.upk").exists());
    }
}

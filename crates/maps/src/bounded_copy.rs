use anyhow::{Result, ensure};
use std::{
    fs::{File, OpenOptions},
    io::Read,
    path::Path,
};
pub fn bounded_copy(source: &Path, target: &Path, maximum: u64) -> Result<()> {
    let input = File::open(source)?;
    ensure!(
        input.metadata()?.len() <= maximum,
        "Source exceeds the expected component size"
    );
    let mut output = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(target)?;
    let count = std::io::copy(&mut input.take(maximum + 1), &mut output)?;
    ensure!(
        count <= maximum,
        "Source grew beyond expected component size while copying"
    );
    output.sync_all()?;
    Ok(())
}

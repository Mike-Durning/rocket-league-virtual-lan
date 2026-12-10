use anyhow::{Result, ensure};
use std::path::Path;
pub(super) fn stage(bundle: &Path, source: &Path, output: &Path) -> Result<()> {
    copy_tree(bundle, &output.join("driver"), &mut 0)?;
    let mut source_bytes = 0;
    copy_tree(source, &output.join("driver-source"), &mut source_bytes)?;
    ensure!(source_bytes > 0, "Driver source bundle is empty");
    let driver = output.join("driver");
    ensure!(
        std::fs::read_dir(&driver)?.filter_map(Result::ok).any(|f| f
            .path()
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("inf"))),
        "Driver bundle requires its signed INF/CAT/SYS package"
    );
    for extension in ["cat", "sys"] {
        ensure!(
            std::fs::read_dir(&driver)?.filter_map(Result::ok).any(|f| f
                .path()
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case(extension))),
            "Driver package is missing {extension}"
        );
    }
    for entry in std::fs::read_dir(&driver)? {
        let path = entry?.path();
        if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("cat"))
        {
            super::verify_signature(&path)?;
        }
    }
    Ok(())
}
fn copy_tree(source: &Path, destination: &Path, total: &mut u64) -> Result<()> {
    ensure!(source.is_dir(), "Driver bundle/source must be directories");
    rl_maps::reject_reparse(source)?;
    std::fs::create_dir_all(destination)?;
    for item in std::fs::read_dir(source)? {
        let item = item?;
        let path = item.path();
        rl_maps::reject_reparse(&path)?;
        let out = destination.join(item.file_name());
        if item.file_type()?.is_dir() {
            copy_tree(&path, &out, total)?;
        } else {
            *total += item.metadata()?.len();
            ensure!(
                *total <= 1024 * 1024 * 1024,
                "Driver/source bundle exceeds 1 GiB"
            );
            std::fs::copy(path, out)?;
        }
    }
    Ok(())
}

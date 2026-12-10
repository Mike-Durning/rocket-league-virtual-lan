use super::*;
pub(super) fn is_package(name: &str) -> bool {
    let n = name.to_lowercase();
    n.ends_with(".upk") || n.ends_with(".udk")
}
pub(super) fn copy_tree(from: &Path, to: &Path, count: &mut usize, total: &mut u64) -> Result<()> {
    for e in fs::read_dir(from)? {
        let e = e?;
        let kind = e.file_type()?;
        *count += 1;
        ensure!(*count <= MAX_MAP_FILES, "Import contains too many entries");
        crate::reject_reparse(&e.path())?;
        ensure!(!kind.is_symlink(), "Import symlinks are not allowed");
        let name = e.file_name();
        let name = name.to_str().context("Non-UTF8 filename")?;
        safe_relative(name)?;
        if kind.is_dir() {
            ensure!(
                to.components().count() < 128,
                "Map folder nesting exceeds limit"
            );
            fs::create_dir_all(to.join(name))?;
            copy_tree(&e.path(), &to.join(name), count, total)?;
        } else if is_package(name) {
            *total = total
                .checked_add(e.metadata()?.len())
                .context("Size overflow")?;
            ensure!(
                *count <= MAX_MAP_FILES && *total <= MAX_MAP_BYTES,
                "Import exceeds limits"
            );
            synced_copy(&e.path(), &to.join(name))?;
        }
    }
    Ok(())
}
pub(super) fn collect_files(base: &Path, folder: &Path, out: &mut Vec<MapFile>) -> Result<()> {
    for e in fs::read_dir(folder)? {
        let p = e?.path();
        if p.is_dir() {
            collect_files(base, &p, out)?;
        } else {
            out.push(MapFile {
                path: p.strip_prefix(base)?.to_string_lossy().replace('\\', "/"),
                size: fs::metadata(&p)?.len(),
                sha256: hash_file(&p)?,
            });
        }
    }
    Ok(())
}

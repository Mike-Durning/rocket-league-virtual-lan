use anyhow::Result;
use rl_maps::MapCache;
#[test]
fn detects_cached_package_corruption() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let cache = MapCache::new(temp.path().join("cache"))?;
    let source = temp.path().join("map.udk");
    std::fs::write(&source, b"known data")?;
    let manifest = cache.import(&source, None)?;
    cache.verify(&manifest)?;
    std::fs::write(
        cache.asset_path(&manifest, &manifest.main_file)?,
        b"tampered",
    )?;
    assert!(cache.verify(&manifest).is_err());
    Ok(())
}
#[test]
fn ambiguous_packages_require_explicit_main_map() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let folder = temp.path().join("input");
    std::fs::create_dir(&folder)?;
    std::fs::write(folder.join("first.udk"), b"first")?;
    std::fs::write(folder.join("second.udk"), b"second")?;
    let cache = MapCache::new(temp.path().join("cache"))?;
    assert!(cache.import(&folder, None).is_err());
    let m = cache.import(&folder, Some("second.udk"))?;
    assert_eq!(m.main_file, "second.udk");
    Ok(())
}

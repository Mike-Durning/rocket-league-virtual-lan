use super::*;
fn fixture() -> (
    tempfile::TempDir,
    MapCache,
    MapManifest,
    PathBuf,
    GameTransaction,
) {
    let t = tempfile::tempdir().unwrap();
    let cache = MapCache::new(t.path().join("cache")).unwrap();
    let map_path = t.path().join("test.udk");
    fs::write(&map_path, b"custom").unwrap();
    let m = cache.import(&map_path, None).unwrap();
    let game = t.path().join("game");
    fs::create_dir_all(game.join("TAGame/CookedPCConsole")).unwrap();
    fs::write(
        game.join("TAGame/CookedPCConsole").join(MAP_SLOT),
        b"original",
    )
    .unwrap();
    let tx = GameTransaction::new(t.path().join("recovery")).unwrap();
    (t, cache, m, game, tx)
}
#[test]
fn restores_after_reopening_process_state() {
    let (t, c, m, g, tx) = fixture();
    tx.prepare(&c, &m, &g).unwrap();
    let reopened = GameTransaction::new(t.path().join("recovery")).unwrap();
    reopened.restore().unwrap();
    assert_eq!(
        fs::read(g.join("TAGame/CookedPCConsole").join(MAP_SLOT)).unwrap(),
        b"original"
    );
    assert!(!reopened.pending());
    reopened.restore().unwrap();
}
#[test]
fn never_overwrites_launcher_updates() {
    let (_t, c, m, g, tx) = fixture();
    tx.prepare(&c, &m, &g).unwrap();
    let slot = g.join("TAGame/CookedPCConsole").join(MAP_SLOT);
    fs::write(&slot, b"launcher update").unwrap();
    assert_eq!(tx.restore().unwrap().conflicts, vec![MAP_SLOT]);
    assert_eq!(fs::read(&slot).unwrap(), b"launcher update");
    assert!(tx.pending());
}
#[test]
fn corrupt_backup_is_not_installed() {
    let (t, c, m, g, tx) = fixture();
    tx.prepare(&c, &m, &g).unwrap();
    let j: TransactionJournal =
        serde_json::from_reader(fs::File::open(t.path().join("recovery/journal.json")).unwrap())
            .unwrap();
    fs::write(
        t.path().join("recovery").join(j.id).join("0.original"),
        b"corrupt",
    )
    .unwrap();
    assert!(tx.restore().is_err());
    assert!(tx.pending());
}

#[test]
fn game_revision_change_blocks_stale_backup_restoration() {
    let (_t, c, m, g, tx) = fixture();
    let exe = g.join("Binaries/Win64/RocketLeague.exe");
    fs::create_dir_all(exe.parent().unwrap()).unwrap();
    fs::write(&exe, b"build one").unwrap();
    tx.prepare(&c, &m, &g).unwrap();
    fs::write(&exe, b"build two").unwrap();
    let slot = g.join("TAGame/CookedPCConsole").join(MAP_SLOT);
    let report = tx.restore().unwrap();
    assert_eq!(report.conflicts.len(), 1);
    assert!(tx.pending());
    assert_eq!(fs::read(&slot).unwrap(), b"custom");
    // A verified original already in place needs no stale backup overwrite.
    fs::write(&slot, b"original").unwrap();
    assert!(tx.restore().unwrap().conflicts.is_empty());
    assert!(!tx.pending());
}

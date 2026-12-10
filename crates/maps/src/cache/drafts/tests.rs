use super::*;
fn fixture() -> (tempfile::TempDir, MapCache, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("rings.udk");
    fs::write(&source, b"original reviewed payload").unwrap();
    let cache = MapCache::new(dir.path().join("cache")).unwrap();
    (dir, cache, source)
}
#[test]
fn external_destination_change_requires_a_new_review() {
    let (_dir, cache, source) = fixture();
    let draft = cache.stage_import(&source, None, None).unwrap();
    // Existing receipts predate the additional destination fields on the public view.
    let receipt = cache.draft_dir(&draft.id).unwrap().join("draft.json");
    let mut legacy: serde_json::Value =
        serde_json::from_reader(fs::File::open(&receipt).unwrap()).unwrap();
    let fields = legacy["draft"].as_object_mut().unwrap();
    fields.remove("destination_changed");
    fields.remove("existing_map");
    atomic_json(&receipt, &legacy).unwrap();
    let original = cache.import(&source, None).unwrap();
    let error = cache.apply_draft(&draft.id, 1).unwrap_err();
    assert_eq!(
        error.downcast_ref::<ControlError>().unwrap().code,
        ErrorCode::Conflict
    );
    assert_eq!(cache.load(&original.id).unwrap(), original);
    let inspected = cache.inspect_draft(&draft.id).unwrap();
    assert!(inspected.destination_changed && inspected.existing_map.is_none());
    assert_eq!(inspected.revision, draft.revision);
    let revised = cache
        .edit_draft(
            &draft.id,
            1,
            "rings.udk".into(),
            inspected.name.clone(),
            inspected.author.clone(),
        )
        .unwrap();
    let updated = cache.inspect_draft(&draft.id).unwrap();
    assert_eq!(updated.existing_map.unwrap().name, original.name);
    assert!(!updated.destination_changed);
    assert_eq!(cache.load(&original.id).unwrap(), original);
    let result = cache.apply_draft(&draft.id, revised.revision).unwrap();
    assert_eq!(result.name, inspected.name);
    assert_eq!(cache.list().unwrap().len(), 1);
}
#[test]
fn interrupted_publication_recovers_from_the_exact_destination() {
    let (_dir, cache, source) = fixture();
    let draft = cache.stage_import(&source, None, None).unwrap();
    let folder = cache.draft_dir(&draft.id).unwrap();
    let mut record = cache.draft_record(&draft.id).unwrap();
    let map = record.proposed();
    record.committing = true;
    atomic_json(&folder.join("draft.json"), &record).unwrap();
    atomic_json(&folder.join("payload/manifest.json"), &map).unwrap();
    fs::rename(folder.join("payload"), cache.folder(&map.id).unwrap()).unwrap();
    assert_eq!(cache.apply_draft(&draft.id, 1).unwrap(), map);
    assert!(cache.inspect_draft(&draft.id).unwrap().applied);
    assert_eq!(cache.list().unwrap().len(), 1);
}
#[test]
fn racing_apply_returns_one_publication_to_both_callers() {
    let (_dir, cache, source) = fixture();
    let draft = cache.stage_import(&source, None, None).unwrap();
    std::thread::scope(|scope| {
        let a = scope.spawn(|| cache.apply_draft(&draft.id, 1));
        let b = scope.spawn(|| cache.apply_draft(&draft.id, 1));
        assert_eq!(a.join().unwrap().unwrap(), b.join().unwrap().unwrap());
    });
    assert_eq!(cache.list().unwrap().len(), 1);
}
#[test]
fn ambiguous_package_remains_available_for_review() {
    let (dir, cache, _) = fixture();
    let package = dir.path().join("course");
    fs::create_dir(&package).unwrap();
    for name in ["a.udk", "b.udk"] {
        fs::write(package.join(name), name).unwrap();
    }
    let draft = cache.stage_import(&package, None, None).unwrap();
    assert!(!draft.issues.is_empty());
    assert!(cache.apply_draft(&draft.id, 1).is_err());
    assert!(cache.list().unwrap().is_empty());
    let fixed = cache
        .edit_draft(
            &draft.id,
            1,
            "b.udk".into(),
            "Course".into(),
            "Workshop".into(),
        )
        .unwrap();
    assert!(fixed.issues.is_empty());
    assert_eq!(
        cache
            .apply_draft(&draft.id, fixed.revision)
            .unwrap()
            .main_file,
        "b.udk"
    );
}

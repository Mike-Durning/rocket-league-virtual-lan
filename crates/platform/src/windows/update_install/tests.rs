use super::*;
#[test]
fn rollback_preserves_anti_replay_sequence_and_cannot_repeat() {
    let dir = tempfile::tempdir().unwrap();
    rl_maps::atomic_json(
        &dir.path().join("active.json"),
        &ActivationState {
            active: "2.0.0".into(),
            previous: Some("1.0.0".into()),
            highest_sequence: 42,
            pending_health: true,
        },
    )
    .unwrap();
    rollback(dir.path()).unwrap();
    let state = read_state(dir.path()).unwrap();
    assert_eq!(state.active, "1.0.0");
    assert_eq!(state.highest_sequence, 42);
    assert!(!state.pending_health);
    assert!(rollback(dir.path()).is_err());
}
#[test]
fn health_is_version_bound_and_activation_paths_are_validated() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("active.json");
    rl_maps::atomic_json(
        &path,
        &ActivationState {
            active: "2.0.0".into(),
            pending_health: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(healthy(dir.path(), "1.0.0").is_err());
    healthy(dir.path(), "2.0.0").unwrap();
    assert!(!read_state(dir.path()).unwrap().pending_health);
    rl_maps::atomic_json(
        &path,
        &ActivationState {
            active: "1..0".into(),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(read_state(dir.path()).is_err());
    rl_maps::atomic_json(
        &path,
        &ActivationState {
            active: "../outside".into(),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(read_state(dir.path()).is_err());
}

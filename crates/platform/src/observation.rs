use std::{
    io::{Read, Seek, SeekFrom},
    path::PathBuf,
};
#[derive(Default)]
pub struct GameObservation {
    pub running: bool,
    pub custom_map_observed: bool,
}
pub fn observe_game() -> GameObservation {
    #[cfg(windows)]
    let running = crate::windows::process::game_running();
    #[cfg(not(windows))]
    let running = false;
    let mut result = GameObservation {
        running,
        custom_map_observed: false,
    };
    if !running {
        return result;
    }
    let Some(dirs) = directories::UserDirs::new() else {
        return result;
    };
    let Some(documents) = dirs.document_dir() else {
        return result;
    };
    let log: PathBuf = documents.join("My Games/Rocket League/TAGame/Logs/Launch.log");
    if let Ok(mut file) = std::fs::File::open(log) {
        let end = file.metadata().map(|m| m.len()).unwrap_or(0);
        let _ = file.seek(SeekFrom::Start(end.saturating_sub(128 * 1024)));
        let mut bytes = vec![];
        if file.take(128 * 1024).read_to_end(&mut bytes).is_ok()
            && let Some(line) = String::from_utf8_lossy(&bytes)
                .lines()
                .rev()
                .find(|l| l.contains("LoadMap:"))
        {
            result.custom_map_observed = line.to_ascii_lowercase().contains("labs_utopia_p");
        }
    }
    result
}

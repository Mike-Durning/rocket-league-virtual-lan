use anyhow::{Result, ensure};
use rl_protocol::GameInstall;
use std::{
    fs,
    path::{Path, PathBuf},
};
pub fn validate_install(root: &Path, launcher: &str) -> Result<GameInstall> {
    let root = root.canonicalize()?;
    ensure!(
        root.join("TAGame/CookedPCConsole/Labs_Utopia_P.upk")
            .is_file(),
        "Selected folder does not contain Utopia Retro"
    );
    ensure!(
        root.join("Binaries/Win64/RocketLeague.exe").is_file(),
        "RocketLeague.exe is missing"
    );
    let manifest = root
        .parent()
        .and_then(Path::parent)
        .map(|p| p.join("appmanifest_252950.acf"));
    let build = manifest
        .and_then(|p| fs::read_to_string(p).ok())
        .and_then(|s| vdf_value(&s, "buildid"))
        .unwrap_or_else(|| "unknown".into());
    Ok(GameInstall {
        root: root.to_string_lossy().into(),
        launcher: launcher.into(),
        build,
    })
}
pub fn discover_installs() -> Vec<GameInstall> {
    let mut roots = vec![];
    if let Some(p) = std::env::var_os("ProgramFiles(x86)") {
        roots.push(PathBuf::from(p).join("Steam"));
    }
    #[cfg(windows)]
    if let Ok(Some(p)) =
        crate::windows::registry::read_user_string("Software\\Valve\\Steam", "SteamPath")
    {
        roots.push(PathBuf::from(p));
    }
    let mut libraries = roots.clone();
    for root in roots {
        if let Ok(vdf) = fs::read_to_string(root.join("steamapps/libraryfolders.vdf")) {
            for line in vdf.lines() {
                if let Some(value) = vdf_value(line, "path") {
                    libraries.push(PathBuf::from(value));
                }
            }
        }
    }
    let mut out = vec![];
    for lib in libraries {
        let root = lib.join("steamapps/common/rocketleague");
        if let Ok(i) = validate_install(&root, "steam") {
            out.push(i);
        }
    }
    let manifests = machine_root_base().join("Epic/EpicGamesLauncher/Data/Manifests");
    if let Ok(entries) = fs::read_dir(manifests) {
        for entry in entries.flatten().take(2000) {
            if entry.path().extension().is_none_or(|e| e != "item") {
                continue;
            }
            let Ok(data) = fs::read(entry.path()) else {
                continue;
            };
            if data.len() > 1024 * 1024 {
                continue;
            }
            if let Ok(v) = serde_json::from_slice::<serde_json::Value>(&data) {
                let Some(root) = v["InstallLocation"].as_str() else {
                    continue;
                };
                let app = v["AppName"].as_str().unwrap_or("Sugar");
                if let Ok(i) = validate_install(Path::new(root), &format!("epic:{app}")) {
                    out.push(i);
                }
            }
        }
    }
    out.sort_by(|a, b| a.root.cmp(&b.root));
    out.dedup_by(|a, b| a.root.eq_ignore_ascii_case(&b.root));
    out
}
fn machine_root_base() -> PathBuf {
    PathBuf::from(std::env::var_os("PROGRAMDATA").unwrap_or_else(|| "C:\\ProgramData".into()))
}
fn vdf_value(text: &str, key: &str) -> Option<String> {
    for line in text.lines() {
        let values: Vec<_> = line.split('"').skip(1).step_by(2).collect();
        if values.first().is_some_and(|s| s.eq_ignore_ascii_case(key)) && values.len() > 1 {
            return Some(values[1].replace("\\\\", "\\"));
        }
    }
    None
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_spaces_and_escaped_windows_paths() {
        assert_eq!(
            vdf_value("\"path\"\t\"D:\\\\My Games\"", "path"),
            Some("D:\\My Games".into())
        );
    }
}

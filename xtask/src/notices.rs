use anyhow::{Result, ensure};
use std::{path::Path, process::Command};
pub fn collect(root: &Path, output: &Path) -> Result<()> {
    let result = Command::new("cargo")
        .args(["metadata", "--locked", "--format-version=1"])
        .current_dir(root)
        .output()?;
    ensure!(
        result.status.success(),
        "Dependency inventory failed: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let metadata: serde_json::Value = serde_json::from_slice(&result.stdout)?;
    let notices = output.join("dependency-licenses");
    std::fs::create_dir_all(&notices)?;
    let mut inventory = vec![];
    for package in metadata["packages"]
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("Missing packages"))?
    {
        let manifest = Path::new(package["manifest_path"].as_str().unwrap());
        let parent = manifest.parent().unwrap();
        let name = format!(
            "{}-{}",
            package["name"].as_str().unwrap(),
            package["version"].as_str().unwrap()
        );
        let directory = notices.join(&name);
        std::fs::create_dir_all(&directory)?;
        collect_tree(parent, parent, &directory, 0)?;
        if let Some(license) = package["license_file"].as_str() {
            let path = parent.join(license);
            if path.is_file() {
                std::fs::copy(path, directory.join("declared-license.txt"))?;
            }
        }
        inventory.push(serde_json::json!({"name":package["name"],"version":package["version"],"license":package["license"],"repository":package["repository"]}));
    }
    std::fs::write(
        output.join("dependencies.json"),
        serde_json::to_vec_pretty(&inventory)?,
    )?;
    Ok(())
}

fn collect_tree(base: &Path, folder: &Path, destination: &Path, depth: u8) -> Result<()> {
    if depth > 12 {
        return Ok(());
    }
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let path = entry.path();
        if kind.is_symlink() {
            continue;
        }
        let file = entry.file_name().to_string_lossy().to_string();
        if kind.is_dir() {
            if ![".git", "target", "tests", "examples", "benches"].contains(&file.as_str()) {
                collect_tree(base, &path, destination, depth + 1)?;
            }
        } else if ["LICENSE", "LICENCE", "COPYING", "NOTICE", "COPYRIGHT"]
            .iter()
            .any(|p| file.to_uppercase().starts_with(p))
        {
            let out = destination.join(path.strip_prefix(base)?);
            std::fs::create_dir_all(out.parent().unwrap())?;
            std::fs::copy(path, out)?;
        }
    }
    Ok(())
}

pub(crate) fn guides(root: &Path, output: &Path) -> Result<()> {
    std::fs::create_dir_all(output.join("docs"))?;
    for name in [
        "BUILDING.md",
        "SELF_HOSTING.md",
        "PROTOCOLS.md",
        "QUALIFICATION.md",
    ] {
        std::fs::copy(root.join("docs").join(name), output.join("docs").join(name))?;
    }
    for name in ["ARCHITECTURE.md", "IMPLEMENTATION-STATUS.md"] {
        std::fs::copy(root.join(name), output.join(name))?;
    }
    for name in ["qualification.example.json", "release-input.example.json"] {
        std::fs::copy(root.join("packaging/windows").join(name), output.join(name))?;
    }
    Ok(())
}

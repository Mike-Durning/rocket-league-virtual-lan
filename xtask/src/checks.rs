use anyhow::{Result, ensure};
use std::path::Path;
pub fn check(root: &Path) -> Result<()> {
    let mut problems = vec![];
    let exceptions = std::fs::read_to_string(root.join("MODULE-MODULARIZATION.md"))?;
    for tree in ["crates", "apps", "xtask", "tests", "packaging"] {
        walk(&root.join(tree), root, &exceptions, &mut problems)?;
    }
    ensure!(problems.is_empty(), "{}", problems.join("\n"));
    std::io::Write::write_all(
        &mut std::io::stdout(),
        b"Module instructions and source-size checks passed.\n",
    )?;
    Ok(())
}
fn walk(folder: &Path, root: &Path, exceptions: &str, problems: &mut Vec<String>) -> Result<()> {
    let guide = folder.join("AGENTS.md");
    if !guide.is_file() {
        problems.push(format!("Missing module instructions: {}", guide.display()));
    } else if !std::fs::read_to_string(&guide)?.contains("](../AGENTS.md)") {
        problems.push(format!(
            "Missing link to parent guidance: {}",
            guide.display()
        ));
    }
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            if !matches!(entry.file_name().to_str(), Some("target" | "__pycache__")) {
                walk(&path, root, exceptions, problems)?;
            }
        } else if path.extension().is_some_and(|e| e == "rs") {
            let text = std::fs::read_to_string(&path)?;
            let lines = text.lines().count();
            let relative = path
                .strip_prefix(root)?
                .to_string_lossy()
                .replace('\\', "/");
            if lines > 200 && !exceptions.contains(&format!("`{relative}`")) {
                problems.push(format!("{relative}: {lines} lines (limit 200; split by intent or document an exception)"));
            }
        }
    }
    Ok(())
}

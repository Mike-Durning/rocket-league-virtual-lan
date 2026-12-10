use anyhow::{Context, Result, ensure};
use std::{
    env,
    path::{Path, PathBuf},
    process::Command,
};

pub(crate) fn build(root: &Path, optimized: bool, review_tools: bool) -> Result<PathBuf> {
    let mode = if optimized { "release" } else { "debug" };
    let target = crate::build_paths::target(root)?;
    let mut cargo = Command::new("cargo");
    cargo
        .current_dir(root)
        .args([
            "build",
            "--locked",
            "-p",
            "rl-desktop",
            "--lib",
            "--target",
            "wasm32-unknown-unknown",
            "--target-dir",
        ])
        .arg(&target);
    if optimized {
        cargo.arg("--release");
    }
    if review_tools {
        cargo.args(["--features", "review-tools"]);
    }
    ensure!(
        cargo.status()?.success(),
        "WASM build failed. Install wasm32-unknown-unknown for the pinned toolchain."
    );
    let tool = env::var_os("RLLAN_WASM_BINDGEN").unwrap_or_else(|| "wasm-bindgen".into());
    let version = Command::new(&tool)
        .arg("--version")
        .output()
        .context("Install wasm-bindgen-cli matching Cargo.lock or set RLLAN_WASM_BINDGEN")?;
    let lock: toml::Value = toml::from_str(&std::fs::read_to_string(root.join("Cargo.lock"))?)?;
    let expected = lock["package"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"].as_str() == Some("wasm-bindgen"))
        .and_then(|p| p["version"].as_str())
        .context("Missing wasm-bindgen package")?;
    ensure!(
        version.status.success()
            && String::from_utf8(version.stdout)?.split_whitespace().last() == Some(expected),
        "Install wasm-bindgen-cli {expected} or set RLLAN_WASM_BINDGEN to the matching executable"
    );
    let scratch = root.join(".local/dev/bundles");
    std::fs::create_dir_all(&scratch)?;
    let bundle = tempfile::Builder::new()
        .prefix("web-")
        .tempdir_in(&scratch)?;
    let wasm = target
        .join("wasm32-unknown-unknown")
        .join(mode)
        .join("rl_desktop.wasm");
    ensure!(
        Command::new(tool)
            .args(["--target", "web", "--no-typescript", "--out-dir"])
            .arg(bundle.path())
            .arg(wasm)
            .status()?
            .success(),
        "Browser binding generation failed"
    );
    let sources = root.join("apps/preview/web");
    let entry = if review_tools {
        for script in ["benchmark.mjs", "input-latency.mjs"] {
            std::fs::copy(sources.join(script), bundle.path().join(script))?;
        }
        "development-entry.js"
    } else {
        "paired-entry.js"
    };
    std::fs::copy(
        sources.join(entry),
        bundle.path().join("companion-entry.js"),
    )?;
    Ok(bundle.keep())
}

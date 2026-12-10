use anyhow::{Context, Result, ensure};
use std::path::{Path, PathBuf};

pub(super) struct Options {
    pub qualification: bool,
    pub evidence: PathBuf,
    pub inputs: PathBuf,
    pub signed_bin: PathBuf,
    pub output: PathBuf,
}

impl Options {
    pub fn parse(root: &Path, args: &[String]) -> Result<Self> {
        let mut qualification = false;
        let mut evidence = root.join("qualification.json");
        let mut inputs = root.join("release-input.json");
        let mut signed_bin = None;
        let mut output = None;
        let mut args = args.iter();
        while let Some(arg) = args.next() {
            if arg == "--qualification" {
                qualification = true;
                continue;
            }
            let path = args
                .next()
                .filter(|p| !p.starts_with("--"))
                .with_context(|| format!("Missing path for {arg}"))?;
            let path = std::path::absolute(path)?;
            match arg.as_str() {
                "--evidence" => evidence = path,
                "--inputs" => inputs = path,
                "--signed-bin" => signed_bin = Some(path),
                "--output" => output = Some(path),
                _ => anyhow::bail!("Unexpected release option {arg}"),
            }
        }
        let output = output.unwrap_or_else(|| {
            if qualification {
                crate::build_paths::qualification(root)
            } else {
                crate::build_paths::distribution(root)
            }
            .join("payload")
        });
        ensure!(
            !qualification || !output.starts_with(crate::build_paths::distribution(root)),
            "Qualification output must be separate from production"
        );
        let signed_bin = match signed_bin {
            Some(path) => path,
            None => crate::build_paths::target(root)?.join("release"),
        };
        Ok(Self {
            qualification,
            evidence,
            inputs,
            signed_bin,
            output,
        })
    }

    pub fn input_path(&self, path: &Path) -> PathBuf {
        self.inputs.parent().unwrap_or(Path::new(".")).join(path)
    }
}

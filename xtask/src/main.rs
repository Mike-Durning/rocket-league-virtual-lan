mod benchmark;
mod build_paths;
mod checks;
mod dev;
mod msi;
mod notices;
mod package;
mod release;
mod web;
fn main() -> anyhow::Result<()> {
    let mut args: Vec<_> = std::env::args().skip(1).collect();
    let checkout = if let Some(i) = args.iter().position(|s| s == "--checkout") {
        let path = args
            .get(i + 1)
            .ok_or_else(|| anyhow::anyhow!("--checkout requires a directory"))?;
        let root = std::path::absolute(path)?;
        anyhow::ensure!(
            root.join("apps/desktop/Cargo.toml").is_file() && root.join("Cargo.lock").is_file(),
            "Select a Rocket League LAN Companion checkout"
        );
        args.drain(i..=i + 1);
        root
    } else {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .to_owned()
    };
    let root = checkout.as_path();
    match args.first().map(String::as_str).unwrap_or("check") {
        "check" => checks::check(root),
        "inventory" => package::inventory(root),
        "candidate" => package::candidate(root),
        "release" => release::package(root, &args[1..]),
        "dev" => dev::run(root, &args[1..]),
        "msi" => msi::build(root, &args[1..]),
        "web" => {
            let optimized = args.iter().any(|a| a == "--release");
            let review_tools = !optimized || args.iter().any(|a| a == "--review-tools");
            let path = web::build(root, optimized, review_tools)?;
            use std::io::Write;
            writeln!(std::io::stdout().lock(), "{}", path.display())?;
            Ok(())
        }
        "bench" => benchmark::run(),
        _ => anyhow::bail!(
            "Use: xtask check | inventory | candidate | release | dev [--once] | msi | web [--release] [--review-tools] | bench"
        ),
    }
}

"""Verify output placement, browser bundle rebuild and retained data in a disposable checkout."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import tomllib

from engine_load import request
from on_demand_contract import wait_for
from paired_host import PairedHost


def digest(path):
    with path.open("rb") as file:
        return hashlib.file_digest(file, "sha256").hexdigest()


def run(command, cwd, *, env=None, timeout=60):
    p = subprocess.run(command, cwd=cwd, env=env, capture_output=True, text=True,
                       encoding="utf8", errors="replace", timeout=timeout)
    assert p.returncode == 0, (command[0], p.returncode, p.stderr[-4000:], p.stdout[-1500:])
    return p.stdout.strip()


def copy_checkout(source, checkout):
    directories = (".cargo", ".github", "apps", "config", "crates", "docs", "packaging", "tests", "xtask")
    files = (".gitattributes", ".gitignore", "AGENTS.md", "ARCHITECTURE.md", "Cargo.toml", "Cargo.lock",
             "IMPLEMENTATION-STATUS.md", "LICENSE-APACHE", "LICENSE-MIT", "MODULE-MODULARIZATION.md",
             "README.md", "rust-toolchain.toml", "THIRD-PARTY-NOTICES.md")
    for name in directories:
        shutil.copytree(source / name, checkout / name, ignore=shutil.ignore_patterns("__pycache__", "target"))
    for name in files:
        shutil.copy2(source / name, checkout / name)


def engine_round(checkout, binaries, bundle, run_dir, saved=None):
    profile = checkout / ".local/dev/profile"
    profile.mkdir(parents=True, exist_ok=True)
    run_dir.mkdir(parents=True)
    cli = [binaries / "rl-cli.exe", "--profile", profile]

    def call(name, args=None):
        return json.loads(run([*cli, name, json.dumps(args or {})], checkout))

    engine = subprocess.Popen([binaries / "rl-engine.exe", "--profile", profile],
                              cwd=checkout, stdin=subprocess.DEVNULL)
    host = PairedHost(binaries, profile, bundle, run_dir)
    try:
        def running():
            assert engine.poll() is None, "Standalone engine exited during startup"
            state = call("status")
            return state if state.get("pid") == engine.pid else None
        state = wait_for(running)
        host.start()
        assert host.submit("status")["Ok"]["pid"] == engine.pid
        code, _, wasm = host.request("GET", "/pkg/rl_desktop_bg.wasm")
        assert code == 200 and wasm[:4] == b"\0asm"
        assert hashlib.sha256(wasm).hexdigest() == digest(bundle / "rl_desktop_bg.wasm")
        if saved is None:
            sample = run_dir / "layout-course.udk"
            sample.write_bytes(b"layout qualification\n" * 1024)
            job_id = call("stage_import", {"path": str(sample)})["job_id"]
        else:
            job_id = saved["job"]["id"]
        wait_for(lambda: call("get_job", {"id": job_id})["state"] == "succeeded")
        message = json.dumps(request(1, "get_job", {"id": job_id})) + "\n"
        mcp = subprocess.run([*cli, "mcp"], input=message, capture_output=True, check=True,
                             encoding="utf8", cwd=checkout, timeout=15)
        job = json.loads(mcp.stdout)["result"]["structuredContent"]
        assert job == call("get_job", {"id": job_id}) == host.submit("get_job", {"id": job_id})["Ok"]
        assert job["result"]["file_count"] == 1
        result = {"identity": state["identity"], "job": job, "settings": host.submit("get_settings")["Ok"]}
        if saved is not None:
            assert result == saved
        return result
    finally:
        host.close()
        try:
            if engine.poll() is None:
                call("shutdown")
                engine.wait(timeout=20)
        finally:
            if engine.poll() is None:
                engine.terminate()
                engine.wait(timeout=10)


def verify(source, checkout, binaries):
    copy_checkout(source, checkout)
    run(["git", "init", "--quiet"], checkout)
    work = checkout / ".local"
    evidence = work / "runs/retained"
    evidence.mkdir(parents=True)
    marker = evidence / "layout.txt"
    marker.write_text("retained run\n", encoding="utf8")
    roots = sorted(p.name for p in checkout.iterdir())
    env = {k: v for k, v in os.environ.items() if k not in ("CARGO_TARGET_DIR", "CARGO_BUILD_TARGET_DIR")}
    run([env.get("RLLAN_WIX", "wix"), "--version"], checkout, env=env)
    metadata = json.loads(run(["cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"],
                              checkout, env=env))
    assert Path(metadata["target_directory"]).resolve() == (work / "target").resolve()

    def xtask(*args):
        return run([binaries / "xtask.exe", *args, "--checkout", checkout], checkout, env=env, timeout=1800)

    xtask("check")
    def build():
        bundle = Path(xtask("web", "--release").splitlines()[-1]).resolve()
        assert bundle.parent == (work / "dev/bundles").resolve() and bundle.name.startswith("web-")
        assert not bundle.is_symlink() and not bundle.is_junction()
        return bundle

    print("Building the browser bundle in the disposable checkout.", flush=True)
    first = build()
    before = engine_round(checkout, binaries, first, work / "runs/before")
    profile = work / "dev/profile"
    retained = {str(p.relative_to(checkout)): digest(p)
                for p in (marker, profile / "engine.json", profile / "frontend.json")}
    wasm_hash = digest(first / "rl_desktop_bg.wasm")
    shutil.rmtree(first)  # build() restricts this to one newly generated bundle in this fixture.
    assert not first.exists()
    print("Rebuilding the cleared bundle and checking retained engine data.", flush=True)
    second = build()
    assert second != first and digest(second / "rl_desktop_bg.wasm") == wasm_hash
    assert all(digest(checkout / f) == h for f, h in retained.items())
    engine_round(checkout, binaries, second, work / "runs/after", before)

    version = tomllib.loads((checkout / "Cargo.toml").read_text())["workspace"]["package"]["version"]
    print("Assembling the fixture MSI and checking its metadata.", flush=True)
    installer = Path(xtask("msi", "--fixture", "--payload", binaries).splitlines()[-1]).resolve()
    assert installer.parent == (work / "packages/qualification" / version / "msi").resolve()
    run(["powershell.exe", "-NoProfile", "-File", checkout / "tests/architecture/msi_contract.ps1",
         "-Msi", installer], checkout)
    ignore = {}
    for name in (second.relative_to(checkout).as_posix(), "release-input.json", "qualification.json"):
        ignore[name] = run(["git", "check-ignore", "-v", name], checkout)
        assert ".gitignore:" in ignore[name]
    for name in (".cargo/config.toml", "packaging/windows/qualification.example.json", "apps/preview/web/index.html"):
        assert subprocess.run(["git", "check-ignore", "-q", name], cwd=checkout).returncode == 1
    assert not (checkout / "target").exists() and not (checkout / "dist").exists()
    after = sorted(p.name for p in checkout.iterdir())
    assert roots == after
    return {"checkout_root_before": roots, "checkout_root_after": after, "cargo_target": ".local/target",
            "bundle_rebuilt": True, "wasm_sha256": wasm_hash, "retained_sha256": retained,
            "retained_job": before["job"]["id"], "retained_identity": before["identity"],
            "msi": str(installer.relative_to(checkout)), "msi_sha256": digest(installer),
            "ignore_rules": ignore, "legacy_output_created": False}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin", type=Path, required=True)
    parser.add_argument("--report", type=Path, required=True)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[2]
    parent = root / ".local/qualification"
    parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=parent, prefix="layout-") as folder:
        checkout = Path(folder).resolve()
        assert checkout.parent == parent.resolve()
        report = verify(root, checkout, args.bin.resolve())
    args.report.parent.mkdir(parents=True, exist_ok=True)
    args.report.write_text(json.dumps(report, indent=2) + "\n", encoding="utf8")
    print("PASS browser bundle rebuild, retained job and settings, MSI placement and Git visibility")

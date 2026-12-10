"""Break and repair an isolated copy of the checkout while the real Dev coordinator runs."""
import argparse
import json
import os
from pathlib import Path
import shutil
import socket
import subprocess
import tempfile
import time
from urllib.request import urlopen


def verify(root, scratch, xtask):
    for name in ("Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "AGENTS.md", "LICENSE-MIT",
                 "LICENSE-APACHE", "THIRD-PARTY-NOTICES.md"):
        shutil.copy2(root / name, scratch / name)
    for name in (".cargo", "apps", "crates", "xtask", "config", "packaging"):
        shutil.copytree(root / name, scratch / name)
    local = scratch / ".local" / "dev"
    profile = local / "profile"
    profile.mkdir(parents=True)
    options = {"resident": True, "idle_seconds": 60, "start_tray_only": True, "notifications": "all"}
    (profile / "engine.json").write_text(json.dumps({"schema_version": 1, "preferences": {}, "options": options}))
    with socket.socket() as port_probe:
        port_probe.bind(("127.0.0.1", 0))
        port = port_probe.getsockname()[1]
    with (scratch / "coordinator.log").open("w") as err:
        proc = subprocess.Popen([str(xtask), "dev", "--checkout", str(scratch), "--port", str(port)],
                                cwd=scratch, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=err)

    def until(check, timeout=420):
        end = time.monotonic() + timeout
        while time.monotonic() < end:
            if proc.poll() is not None:
                raise AssertionError(f"Coordinator exited with {proc.returncode}")
            value = check()
            if value:
                return value
            time.sleep(0.2)
        diagnostic = local / "last-failure.txt"
        message = diagnostic.read_text() if diagnostic.is_file() else "No saved failure"
        raise AssertionError(f"Dev transition timed out. {message}")

    def generation():
        path = local / "current.json"
        return json.loads(path.read_text(encoding="utf8")) if path.exists() else {}

    def cli(selected, op, args=None):
        run = subprocess.run([str(Path(selected["bin"]) / "rl-cli.exe"), "--profile", str(profile),
                              op, json.dumps(args or {})], encoding="utf8", capture_output=True, timeout=30)
        assert run.returncode == 0, (op, run.stdout, run.stderr)
        return json.loads(run.stdout)

    def verify_host(selected):
        with urlopen(selected["origin"] + "/", timeout=4) as page:
            assert page.status == 200 and b"companion" in page.read()

    try:
        initial = until(generation)
        first = cli(initial, "status")
        assert first["running"]
        verify_host(initial)
        fixture = scratch / "course.udk"
        fixture.write_bytes(b"Dev import " * 4096)
        saved = cli(initial, "stage_import", {"path": str(fixture)})["job_id"]
        until(lambda: cli(initial, "get_job", {"id": saved})["state"] == "succeeded", 12)
        entry = scratch / "apps" / "cli" / "src" / "main.rs"
        good = entry.read_bytes()
        entry.write_bytes(good + b'\ncompile_error!("intentional Dev fixture");\n')
        failure = local / "last-failure.txt"
        until(failure.is_file)
        assert "intentional Dev fixture" in (local / "build.log").read_text(errors="replace")
        assert generation() == initial and cli(initial, "status")["pid"] == first["pid"]
        verify_host(initial)
        assert cli(initial, "get_job", {"id": saved})["state"] == "succeeded"
        print("PASS previous generation served the same engine, preview and job during a real compiler error", flush=True)
        entry.write_bytes(good)
        def replaced():
            current = generation()
            return current if current and current["bin"] != initial["bin"] else None
        promoted = until(replaced)
        second = cli(promoted, "status")
        assert first["pid"] != second["pid"] and first["identity"] == second["identity"]
        assert promoted["origin"] == initial["origin"] and promoted["profile"] == initial["profile"]
        assert cli(promoted, "get_job", {"id": saved})["state"] == "succeeded"
        verify_host(promoted)
        until(lambda: not failure.exists(), 5)
        print("PASS repaired build became active on the same origin and retained the profile identity and accepted job")
    finally:
        proc.terminate()
        proc.wait(timeout=15)
        # The host follows the coordinator's stdin. Only close a shell belonging to this disposable profile.
        runs = local / "runs"
        candidates = sorted(runs.glob("set-*"), key=lambda path: path.stat().st_mtime, reverse=True)
        for candidate in candidates:
            desktop = candidate / "rl-desktop.exe"
            if desktop.is_file():
                subprocess.run([str(desktop), "--profile", str(profile), "--exit-shell"],
                               capture_output=True, timeout=40)
        deadline = time.monotonic() + 10
        while time.monotonic() < deadline:
            with socket.socket() as probe:
                if probe.connect_ex(("127.0.0.1", port)) != 0:
                    break
            time.sleep(0.05)
        else:
            raise AssertionError("Dev preview outlived its owning coordinator")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--bin", type=Path, required=True)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[2]
    local = root / ".local" / "qualification"
    local.mkdir(parents=True, exist_ok=True)
    os.environ.setdefault("CARGO_TARGET_DIR", str(args.bin.resolve().parent))
    with tempfile.TemporaryDirectory(dir=local, prefix="dev-") as folder:
        checkout = Path(folder).resolve()
        assert checkout.parent == local.resolve()
        verify(root, checkout, args.bin.resolve() / "xtask.exe")

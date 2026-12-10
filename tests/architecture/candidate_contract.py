"""Check the real qualification package and protect a previous candidate during a failed build."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import tempfile
import tomllib

from layout_contract import copy_checkout, digest


def verify(root, binaries, checkout):
    version = tomllib.loads((root / "Cargo.toml").read_text())["workspace"]["package"]["version"]
    relative = Path(".local/packages/qualification") / version / "candidate"
    candidate = root / relative
    manifest = json.loads((candidate / "candidate.json").read_bytes())
    assert manifest["version"] == version and manifest["public_release"] is False
    names = {f"rl-{name}.exe" for name in ("desktop", "engine", "cli", "preview", "launcher", "broker", "setup", "server")}
    assert {item["name"] for item in manifest["files"]} == names
    for item in manifest["files"]:
        path = candidate / item["name"]
        assert path.stat().st_size == item["size"]
        assert digest(path) == item["sha256"] == digest(binaries / item["name"])
    for name in ("qualification.example.json", "release-input.example.json"):
        assert digest(candidate / name) == digest(root / "packaging/windows" / name)
    inventory = json.loads((candidate / "dependencies.json").read_bytes())
    assert inventory and inventory == json.loads((root / ".local/packages/dependencies.json").read_bytes())
    assert all((candidate / "dependency-licenses" / f"{p['name']}-{p['version']}").is_dir() for p in inventory)

    copy_checkout(root, checkout)
    previous = checkout / relative
    previous.mkdir(parents=True)
    (previous / "rl-desktop.exe").write_bytes(b"previous fixture payload")
    (previous / "candidate.json").write_text('{"fixture":"previous"}', encoding="utf8")
    retained = {p.name: digest(p) for p in previous.iterdir()}
    partial = checkout / ".local/partial-target"
    (partial / "release").mkdir(parents=True)
    (partial / "release/rl-desktop.exe").write_bytes(b"incomplete fixture build")
    failure = subprocess.run([binaries / "xtask.exe", "candidate", "--checkout", checkout],
                             cwd=checkout, env={**os.environ, "CARGO_TARGET_DIR": str(partial)},
                             capture_output=True, timeout=30, encoding="utf8")
    assert failure.returncode and "Build release binaries first" in failure.stderr
    assert {p.name: digest(p) for p in previous.iterdir()} == retained
    assert not list(previous.parent.glob(".candidate-*"))
    return {"candidate": relative.as_posix(), "components_verified": len(names),
            "dependency_entries": len(inventory), "examples_match_source": True,
            "incomplete_rebuild_rejected": True, "previous_candidate_preserved": True,
            "manifest_sha256": digest(candidate / "candidate.json")}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin", required=True, type=Path)
    parser.add_argument("--report", required=True, type=Path)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[2]
    parent = root / ".local/qualification"
    parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=parent, prefix="candidate-") as folder:
        checkout = Path(folder).resolve()
        assert checkout.parent == parent.resolve()
        report = verify(root, args.bin.resolve(), checkout)
    args.report.parent.mkdir(parents=True, exist_ok=True)
    args.report.write_text(json.dumps(report, indent=2) + "\n", encoding="utf8")
    print("PASS eight package payloads, dependency inventory, packaging templates and failed rebuild recovery")

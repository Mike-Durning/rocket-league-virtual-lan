"""Run and measure one agent's application interface on an assigned disposable profile."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import time

from on_demand_contract import wait_for
from profile_contract import MODERN


def encode(value):
    return json.dumps(value, ensure_ascii=False, separators=(",", ":")).encode("utf8")


def run_cli(executable, profile, args, stdin=None):
    return subprocess.run([executable, "--profile", profile, *args], input=stdin,
                          stdin=subprocess.DEVNULL if stdin is None else None,
                          capture_output=True, timeout=35)


def read_cli(executable, profile, name):
    reply = run_cli(executable, profile, [name])
    reply.check_returncode()
    return json.loads(reply.stdout)


def stop_profile(executable, profile):
    if read_cli(executable, profile, "status").get("running"):
        read_cli(executable, profile, "shutdown")
        wait_for(lambda: read_cli(executable, profile, "status") == {"running": False})


def prepare(directory, binaries, evidence):
    assert directory.is_dir() and not any(directory.iterdir())
    evidence.mkdir(parents=True, exist_ok=True)
    if any(evidence.glob("agent-*.json*")):
        raise FileExistsError(f"Agent evidence already exists in {evidence}. Select a new run directory.")
    source = directory / "TrialCourse.udk"
    source.write_bytes(bytes(range(256)) * 256)
    executable = binaries.resolve() / "rl-cli.exe"
    baseline = {}
    try:
        for interface in ("cli", "mcp"):
            profile = directory / interface
            assert read_cli(executable, profile, "status") == {"running": False}
            started = read_cli(executable, profile, "start")
            assert started["running"] and read_cli(executable, profile, "snapshot")["maps"] == []
            assert read_cli(executable, profile, "list_jobs")["jobs"] == []
            baseline[interface] = {"pid": started["pid"], "api_version": started["api_version"],
                                   "map_count": 0, "job_count": 0, "settings": read_cli(executable, profile, "get_settings")}
        assert baseline["cli"]["settings"] == baseline["mcp"]["settings"]
        case = {"folder": str(directory), "executable": str(executable), "source": str(source),
                "source_bytes": source.stat().st_size, "source_sha256": hashlib.sha256(source.read_bytes()).hexdigest(),
                "evidence": str(evidence.resolve()), "initial": baseline}
        (directory / "case.json").write_bytes(encode(case))
        (evidence / "agent-baseline.json").write_text(json.dumps(case, indent=2), encoding="utf8")
    except BaseException:
        for interface in ("cli", "mcp"):
            stop_profile(executable, directory / interface)
        raise
    return directory


def exchange(case, interface, raw):
    requested = json.loads(raw)
    profile = Path(case["folder"]) / interface
    if interface == "cli":
        assert isinstance(requested, list) and "mcp" not in requested
        args = [s if isinstance(s, str) else encode(s).decode() for s in requested]
        assert not any(s.startswith("--profile") for s in args)
        response = run_cli(case["executable"], profile, args)
        shown = response.stdout + response.stderr
        sent = encode(args)
        operation = args[0] if args else "(default)"
    else:
        method = requested["method"]
        params = dict(requested.get("params", {}))
        params["_meta"] = MODERN
        sent = encode({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}) + b"\n"
        response = run_cli(case["executable"], profile, ["mcp"], sent)
        message = json.loads(response.stdout)
        result = message.get("result", {})
        shown = encode(result.get("structuredContent", message.get("result", message))) + b"\n" + response.stderr
        operation = params.get("name", method)
    log = Path(case["evidence"]) / f"agent-{interface}-calls.jsonl"
    row = {"operation": operation, "at_ns": time.time_ns(), "request": requested,
           "input_bytes": len(raw.encode("utf8")), "shown_bytes": len(shown), "output": shown.decode("utf8"),
           "transport_request_bytes": len(sent), "process_output_bytes": len(response.stdout) + len(response.stderr),
           "exit": response.returncode}
    with log.open("ab") as file:
        file.write(encode(row) + b"\n")
    sys.stdout.buffer.write(shown)
    return response.returncode


def verify(case):
    source = Path(case["source"])
    evidence = Path(case["evidence"])
    outcomes = {}
    for interface in ("cli", "mcp"):
        profile = Path(case["folder"]) / interface
        inventory = read_cli(case["executable"], profile, "snapshot")["maps"]
        assert len(inventory) == 1, inventory
        published = profile / "cache" / "maps" / inventory[0]["id"] / "files" / source.name
        assert published.read_bytes() == source.read_bytes()
        journal = [json.loads(row) for row in (evidence / f"agent-{interface}-calls.jsonl").read_bytes().splitlines()]
        outcomes[interface] = {"map": inventory[0], "sha256": hashlib.sha256(published.read_bytes()).hexdigest(),
                               "map_count": 1, "calls": len(journal), "operations": [r["operation"] for r in journal],
                               "request_bytes": sum(r["input_bytes"] for r in journal),
                               "displayed_reply_bytes": sum(r["shown_bytes"] for r in journal)}
    assert outcomes["cli"]["map"] == outcomes["mcp"]["map"]
    (evidence / "agent-outcomes.json").write_text(json.dumps(outcomes, indent=2) + "\n", encoding="utf8")
    print(json.dumps(outcomes, indent=2))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=["prepare", "cli", "mcp", "verify"])
    parser.add_argument("--bin", type=Path)
    parser.add_argument("--evidence", type=Path)
    args = parser.parse_args()
    if args.action == "prepare":
        root = Path(__file__).resolve().parents[2] / ".local" / "qualification"
        root.mkdir(parents=True, exist_ok=True)
        print(prepare(Path(tempfile.mkdtemp(prefix="agent-trials-", dir=root)), args.bin, args.evidence))
    else:
        case = json.loads(Path("case.json").read_bytes())
        if args.action == "verify":
            try:
                verify(case)
            finally:
                for interface in ("cli", "mcp"):
                    stop_profile(case["executable"], Path(case["folder"]) / interface)
        else:
            sys.exit(exchange(case, args.action, sys.stdin.read().strip()))

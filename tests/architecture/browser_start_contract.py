"""Explicit browser Start must honor tray mode even when MCP won the startup race."""
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import subprocess
import time

from engine_load import request


def profile_roles(binaries, profile, job_id):
    observer = Path(__file__).with_name("observe_native.ps1")
    observed = subprocess.run(["powershell.exe", "-NoProfile", "-File", observer,
                               "-Bin", binaries, "-Profile", profile, "-JobId", job_id],
                              capture_output=True, encoding="utf8", check=True, timeout=15)
    rows = json.loads(observed.stdout)["processes"]
    return {role: [p["pid"] for p in rows if p["role"] == role]
            for role in ("engine", "shell", "graphics")}


def verify_headless_first(binaries, profile, submit, job_id):
    assert submit("status") == {"Ok": {"running": False}}
    cli = [binaries / "rl-cli.exe", "--profile", profile]
    reply = subprocess.run([*cli, "mcp"], input=json.dumps(request(1, "start", {})) + "\n",
                           capture_output=True, encoding="utf8", check=True, timeout=20)
    started = json.loads(reply.stdout)["result"]["structuredContent"]
    pid = started["pid"]
    assert submit("status")["Ok"]["pid"] == pid
    before = profile_roles(binaries, profile, job_id)
    assert before == {"engine": [pid], "shell": [], "graphics": []}, before

    with ThreadPoolExecutor(max_workers=2) as pool:
        starts = list(pool.map(lambda _: submit("start")["Ok"], range(2)))
    assert all(s["pid"] == pid and s["identity"] == started["identity"] for s in starts), starts
    end = time.monotonic() + 6
    while True:
        after = profile_roles(binaries, profile, job_id)
        assert after["engine"] == [pid] and not after["graphics"], after
        if len(after["shell"]) == 1:
            break
        assert time.monotonic() < end, f"Browser Start returned success without the saved tray shell: {after}"

    assert submit("start")["Ok"]["pid"] == pid
    repeated = profile_roles(binaries, profile, job_id)
    assert repeated == after, (after, repeated)
    subprocess.run([binaries / "rl-desktop.exe", "--profile", profile, "--exit-shell"],
                   check=True, timeout=40)
    assert submit("status") == {"Ok": {"running": False}}
    return {"frontend": "paired loopback HTTP API", "start_tray_only": True,
            "mcp_pid": pid, "browser_start_pids": [s["pid"] for s in starts],
            "before_browser_start": before, "after_browser_start": after,
            "after_repeated_start": repeated, "stopped_after_shell_exit": True}

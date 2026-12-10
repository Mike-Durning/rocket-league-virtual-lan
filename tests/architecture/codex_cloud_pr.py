"""Dispatch a PR smoke check to a browser-enabled Codex Cloud environment and verify its receipt."""
import argparse
import json
import os
from pathlib import Path
import re
import secrets
import subprocess
import time
from urllib.parse import urlsplit
from codex_smoke_events import verify_reload

RECEIPT = ".local/runs/codex-pr/result.json"


def receipt_from_diff(diff):
    # Treat the remote diff as data. Only a newly added, single receipt is accepted.
    lines = diff.splitlines()
    if (lines.count(f"diff --git a/{RECEIPT} b/{RECEIPT}") != 1
            or sum(line.startswith("diff --git ") for line in lines) != 1
            or "--- /dev/null" not in lines or f"+++ b/{RECEIPT}" not in lines):
        raise ValueError("Expected a new Codex smoke receipt as the only changed file")
    hunks = [i for i, line in enumerate(lines) if line.startswith("@@ ")]
    if len(hunks) != 1:
        raise ValueError("Expected one added JSON document")
    body = lines[hunks[0] + 1:]
    if not body or not all(line.startswith("+") for line in body):
        raise ValueError("Unexpected receipt contents")
    return json.loads("\n".join(line[1:] for line in body))


def verify(report, commit, run):
    if report.get("commit") != commit or report.get("ci_run") != run:
        raise ValueError("Receipt belongs to a different commit or run")
    original = ["play", "maps", "rooms", "friends", "settings"]
    swapped = [original[1], original[0], *original[2:]]
    if report.get("saved_navigation_after_reload") != swapped or not isinstance(report.get("engine_pid"), int):
        raise ValueError("Missing engine or persisted navigation evidence")
    verify_reload(report["observations"], original, swapped)


def cloud(*args, timeout=75):
    return subprocess.run(["codex", "cloud", *args], capture_output=True, text=True, timeout=timeout)


def run_check(env_id, base, pr, commit):
    run = secrets.token_hex(16)
    prompt = f"""Run the automated UI smoke check in this Codex Cloud environment using its built-in browser.
Fetch origin refs/pull/{pr}/head and verify FETCH_HEAD equals {commit}. Test that exact commit
in a disposable local clone, leaving the initial task checkout at its base revision.
Use the tested checkout's locked toolchain, wasm32-unknown-unknown and matching wasm-bindgen CLI.
Build release packages rl-engine-worker, rl-preview, rl-cli and xtask. Build the normal bundle with
cargo run -p xtask --release --locked -- web --release and use its printed directory for ASSETS.
Run python3 -u tests/architecture/codex_browser_smoke.py --bin .local/target/release --assets ASSETS
--report {RECEIPT} --ci-run {run} as one command. Open its private link only in the built-in Codex browser.
Use Browser Use's Playwright controls to read data-smoke-targets on the rendered #companion canvas.
Click the canvas at the current CSS coordinates for nav.settings, appearance.order and appearance.order.play.down.
Scroll the Settings content to bring each control into view as needed. Wait for Maps first, then reload.
Once Maps is first again, copy the current canvas data-smoke-observations attribute verbatim to the
capture file printed by the fixture. Use the rendered page's Playwright locator to read the attribute.
Wait for the fixture to exit successfully. Copy its unmodified report to {RECEIPT} in the initial
task checkout and stage just that file with git add -f so the task diff contains only the receipt.
Do not create commits or push. If Browser Use is unavailable,
the build fails, or the fixture times out, report the failure. Do not launch any other browser,
simulate pointer events, substitute API calls or create a receipt by hand."""
    submission = cloud("exec", "--env", env_id, "--branch", base, "--attempts", "1", prompt)
    if submission.returncode:
        raise RuntimeError("Codex Cloud rejected submission. Check the CI identity and environment access.")
    url = urlsplit(submission.stdout.strip())
    task = url.path.rstrip("/").split("/")[-1]
    if url.scheme != "https" or not re.fullmatch(r"task_[A-Za-z0-9_-]+", task):
        raise ValueError("Codex Cloud did not return a task URL")
    print("Submitted Codex browser check", task, flush=True)
    deadline = time.monotonic() + 2700
    while time.monotonic() < deadline:
        status = cloud("status", task)
        if status.returncode == 0 and status.stdout.startswith("[READY]"):
            break
        if status.stdout.startswith(("[ERROR]", "[APPLIED]")):
            raise RuntimeError(f"Codex browser task {task} ended without a usable result")
        time.sleep(15)
    else:
        raise TimeoutError(f"Timed out waiting for Codex browser task {task}")
    result = cloud("diff", task)
    result.check_returncode()
    report = receipt_from_diff(result.stdout)
    verify(report, commit, run)
    return {"codex_cloud_task": task, **report}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--base", required=True)
    parser.add_argument("--pr", type=int, required=True)
    parser.add_argument("--commit", required=True)
    parser.add_argument("--report", type=Path, required=True)
    args = parser.parse_args()
    if args.pr <= 0 or not re.fullmatch(r"[0-9a-f]{40}", args.commit):
        parser.error("Expected a pull-request number and full commit SHA")
    env_id = os.environ.get("CODEX_BROWSER_ENVIRONMENT")
    if not env_id:
        parser.error("Set CODEX_BROWSER_ENVIRONMENT to a repository-connected Codex environment with Browser Use")
    receipt = run_check(env_id, args.base, args.pr, args.commit)
    args.report.parent.mkdir(parents=True, exist_ok=True)
    args.report.write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf8")
    print("PASS Codex browser rendered, persisted and restored page order for", args.commit)

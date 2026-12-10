"""Run a PR smoke check in Codex Cloud and validate its rendered navigation receipt."""
import argparse
import json
import os
from pathlib import Path
import re
import secrets
import subprocess
import tempfile
import uuid

from codex_smoke_events import verify_reload


def verify(report, commit, run):
    if report.get("commit") != commit or report.get("ci_run") != run:
        raise ValueError("Receipt belongs to a different commit or run")
    original = ["play", "maps", "rooms", "friends", "settings"]
    swapped = [original[1], original[0], *original[2:]]
    pid = report.get("engine_pid")
    if report.get("saved_navigation_after_reload") != swapped or type(pid) is not int or pid <= 0:
        raise ValueError("Missing engine or persisted navigation evidence")
    verify_reload(report["observations"], original, swapped)


def cloud_chat(events):
    events.seek(0)
    for line in events:
        try:
            event = json.loads(line)
        except json.JSONDecodeError:
            continue
        if event.get("type") == "thread.started":
            return str(uuid.UUID(event["thread_id"]))
    return None


def run_check(env_id, pr, commit):
    run = secrets.token_hex(16)
    prompt = f"""Run the rendered UI smoke test in the GitHub repository selected for this Codex Cloud chat.
Use the built-in Codex browser. Fetch origin refs/pull/{pr}/head and verify FETCH_HEAD equals {commit}.
Check out that exact commit in the disposable cloud workspace. Use the checkout's locked toolchain,
wasm32-unknown-unknown target and matching wasm-bindgen CLI. Build release packages rl-engine-worker,
rl-preview, rl-cli and xtask. Build the ordinary paired bundle with
cargo run -p xtask --release --locked -- web --release and use its printed directory for ASSETS.
Run python3 -u tests/architecture/codex_browser_smoke.py --bin .local/target/release --assets ASSETS
--report .local/runs/codex-pr/result.json --ci-run {run} as one command. Open its private link
in the built-in Codex browser. Using Browser Use's Playwright controls, read data-smoke-targets
on the #companion canvas and click the current CSS coordinates of nav.settings, appearance.order,
and appearance.order.play.down. Scroll the Settings pane to reveal the controls as needed.
Wait for Maps to be first, reload, and verify Maps is first in the reloaded document. Read the
canvas data-smoke-observations attribute through the browser and copy it verbatim to the temporary
capture file printed by the fixture. Wait for a successful exit. Return the exact JSON from
.local/runs/codex-pr/result.json as your entire final response. If you cannot complete a step,
return a JSON object with failed_stage equal to checkout, build, browser, or verification.
Do not launch another browser, simulate input, substitute engine calls, manufacture a receipt,
or create a commit or push. Keep the private pairing link out of your final response."""
    with tempfile.TemporaryDirectory(prefix="codex-pr-") as directory, tempfile.TemporaryFile(
            mode="w+t", encoding="utf8") as events:
        reply = Path(directory) / "reply.json"
        args = ["codex", "exec", "--cloud"]
        if env_id:
            args.extend(["--env", env_id])
        args.extend(["--json", "--output-last-message", str(reply), "-"])
        result = subprocess.run(args, input=prompt, text=True, stdout=events, stderr=subprocess.DEVNULL,
                                timeout=2700)
        chat = cloud_chat(events)
        if chat:
            print("Codex Cloud chat", chat, flush=True)
        if result.returncode or not reply.exists():
            raise RuntimeError("Codex Cloud did not complete. Check the CI identity, repository access and Cloud chat.")
        if not 0 < reply.stat().st_size <= 128 * 1024:
            raise ValueError("Expected a bounded JSON receipt from the Cloud chat")
        report = json.loads(reply.read_text(encoding="utf8"))
    if report.get("failed_stage") in ("checkout", "build", "browser", "verification"):
        raise RuntimeError("Codex Cloud could not complete the " + report["failed_stage"] + " step")
    verify(report, commit, run)
    return {**report, "codex_cloud_chat": chat}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pr", type=int, required=True)
    parser.add_argument("--commit", required=True)
    parser.add_argument("--report", type=Path, required=True)
    args = parser.parse_args()
    if args.pr <= 0 or not re.fullmatch(r"[0-9a-f]{40}", args.commit):
        parser.error("Expected a pull-request number and full commit SHA")
    receipt = run_check(os.getenv("CODEX_BROWSER_ENVIRONMENT"), args.pr, args.commit)
    args.report.parent.mkdir(parents=True, exist_ok=True)
    args.report.write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf8")
    print("PASS Codex browser rendered, persisted and restored page order for", args.commit)

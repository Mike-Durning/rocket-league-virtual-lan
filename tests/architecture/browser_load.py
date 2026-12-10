"""Keep a disposable engine's real import queue busy while its browser is exercised."""
import argparse
from collections import Counter
import json
from pathlib import Path
import subprocess
import tempfile
import time

from engine_load import request, timings


def exercise(binaries, run_dir, seconds):
    profile = run_dir / "profile"
    cmd = [binaries / "rl-cli.exe", "--profile", profile]

    def cli(name, args=None):
        result = subprocess.run([*cmd, name, json.dumps(args or {})], capture_output=True,
                                check=True, timeout=20, encoding="utf8")
        return json.loads(result.stdout)

    def batch(name, inputs):
        if not inputs:
            return []
        commands = [json.dumps(request(i, name, arguments)) for i, arguments in enumerate(inputs)]
        result = subprocess.run([*cmd, "mcp"], input="\n".join(commands) + "\n",
                                capture_output=True, check=True, timeout=30, encoding="utf8")
        replies = sorted(map(json.loads, result.stdout.splitlines()), key=lambda row: row["id"])
        assert [r["id"] for r in replies] == list(range(len(commands))), replies
        return [r["result"]["structuredContent"] for r in replies]

    initial = cli("status")
    assert initial["running"] and not initial["room"] and not initial["draining"], initial
    pending = set()
    discarded = []
    totals = Counter()
    cli_lookups = []

    def submit(count):
        for row in batch("stage_import", [{"path":str(source)}] * count):
            if "job_id" in row:
                assert row["job_id"] not in pending
                pending.add(row["job_id"])
                totals["accepted"] += 1
            else:
                assert row["error"]["code"] == "busy" and row["error"]["retryable"], row
                totals["retryable_queue_rejections"] += 1

    def reap():
        drafts = []
        for job in batch("get_job", [{"id": job_id} for job_id in sorted(pending)]):
            if job["state"] in ("queued", "running"):
                continue
            pending.remove(job["id"])
            if job["state"] == "succeeded":
                assert job["result"]["file_count"] == 1025, job
                drafts.append({"id": job["result"]["draft_id"], "revision": job["result"]["revision"]})
                totals["staged"] += 1
            else:
                assert job["error"]["code"] == "busy", job
                totals["draft_quota_rejections"] += 1
        for receipt in batch("discard_draft", drafts):
            discarded.append(receipt["job_id"])

    with tempfile.TemporaryDirectory(prefix="browser-load-source-", dir=run_dir) as folder:
        source = Path(folder)
        block = bytes(range(256)) * 256
        (source / "browser-course.udk").write_bytes(block * 16)
        for i in range(1024):
            (source / f"asset-{i}.upk").write_bytes(block)
        submit(14)
        end = time.monotonic() + seconds
        while time.monotonic() < end:
            status = cli("status")
            assert status["pid"] == initial["pid"] and not status["draining"], status
            totals["status_samples"] += 1
            totals["full_status_samples"] += status["available_import_slots"] == 0
            if pending:
                job_id = min(pending)
                start = time.perf_counter()
                assert cli("get_job", {"id":job_id})["id"] == job_id
                cli_lookups.append((time.perf_counter() - start) * 1000)
            reap()
            submit(max(0, 10 - len(pending)))
            time.sleep(.12)
        limit = time.monotonic() + 120
        while pending:
            assert time.monotonic() < limit, pending
            reap()
            time.sleep(.1)
        for job_id in discarded:
            while (job := cli("get_job", {"id": job_id}))["state"] in ("queued", "running"):
                assert time.monotonic() < limit
                time.sleep(.05)
            assert job["state"] == "succeeded", job
    assert totals["accepted"] == totals["staged"] + totals["draft_quota_rejections"]
    assert totals["full_status_samples"] and totals["retryable_queue_rejections"]
    return dict(totals, engine_pid=initial["pid"], package_files=1025, package_bytes=1040*65536,
                admission_seconds=seconds, cli_lookup_including_process_start=timings(cli_lookups))


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--bin", type=Path, required=True)
    parser.add_argument("--run-dir", type=Path, required=True,
                        help="Dedicated test directory containing the paired browser's profile subdirectory")
    parser.add_argument("--seconds", type=int, default=30)
    args = parser.parse_args()
    print(json.dumps(exercise(args.bin.resolve(), args.run_dir.resolve(), args.seconds), indent=2))

"""Measure local client reads while real import workers run and the bounded queue drains."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
import math
from pathlib import Path
import subprocess
import tempfile
import time

from profile_contract import MODERN


def request(index, name, arguments):
    return {"jsonrpc": "2.0", "id": index, "method": "tools/call",
            "params": {"_meta": MODERN, "name": name, "arguments": arguments}}


def timings(samples):
    ordered = sorted(samples)
    return {name: round(ordered[math.ceil(len(ordered) * fraction) - 1], 2)
            for name, fraction in (("p50_ms", 0.5), ("p95_ms", 0.95))} | {"samples": len(ordered)}


def verify(binaries, directory):
    command = [str(binaries / "rl-cli.exe"), "--profile", str(directory / "profile")]

    def cli(name, args=None, extra=()):
        run = subprocess.run(command + list(extra) + [name, json.dumps(args or {})],
                             capture_output=True, timeout=25, encoding="utf8")
        assert run.stdout.strip(), (name, run.returncode, run.stderr)
        return json.loads(run.stdout)

    def wait_until(check, seconds=20):
        deadline = time.monotonic() + seconds
        while time.monotonic() < deadline:
            value = check()
            if value:
                return value
            time.sleep(0.025)
        raise AssertionError("Timed out waiting for " + str(check))

    def burst():
        # Stay below the adapter's own concurrency limit so rejection is attributable to the engine.
        lines = [request(i, "stage_import", {"path": str(source)}) for i in range(12)]
        run = subprocess.run(command + ["mcp"], input="".join(json.dumps(l) + "\n" for l in lines),
                             capture_output=True, encoding="utf8", timeout=30, check=True)
        rows = sorted(map(json.loads, run.stdout.splitlines()), key=lambda r: r["id"])
        assert [r["id"] for r in rows] == list(range(12)), rows
        return [r["result"]["structuredContent"] for r in rows]

    def read_during_monitor(operation, arguments):
        started = time.perf_counter()
        monitor.stdin.write(json.dumps(request(1, operation, arguments)) + "\n")
        monitor.stdin.flush()
        reply = json.loads(monitor.stdout.readline())["result"]
        assert not reply["isError"], reply
        return (time.perf_counter() - started) * 1000, reply["structuredContent"]

    source = directory / "package"
    source.mkdir()
    block = bytes(range(256)) * 256
    (source / "course.udk").write_bytes(block * 32)
    for i in range(192):
        (source / f"asset-{i}.upk").write_bytes(block)
    start = cli("start")
    assert start["running"], start
    monitor = subprocess.Popen(command + ["mcp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                               stderr=subprocess.PIPE, text=True, encoding="utf8")
    try:
        read_during_monitor("status", {})
        baseline = [read_during_monitor("status", {})[0] for _ in range(40)]
        with ThreadPoolExecutor(max_workers=2) as pool:
            batches = [pool.submit(burst) for _ in range(2)]
            submissions = [row for batch in batches for row in batch.result()]
        accepted = [r["job_id"] for r in submissions if "job_id" in r]
        rejected = [r["error"] for r in submissions if "error" in r]
        assert accepted and rejected and len(accepted) + len(rejected) == 24, submissions
        assert all(e["code"] == "busy" and e["retryable"] for e in rejected), rejected
        assert len(set(accepted)) == len(accepted)
        loaded, full_reads, progress_reads, cli_times = [], 0, [], []
        for _ in range(48):
            ms, status = read_during_monitor("status", {})
            assert status["pid"] == start["pid"] and not status["draining"], status
            loaded.append(ms)
            full_reads += status["available_import_slots"] == 0
            ms, job = read_during_monitor("get_job", {"id": accepted[0]})
            progress_reads.append(ms)
            if len(loaded) % 6 == 0:
                begin = time.perf_counter()
                assert cli("get_job", {"id": job["id"]})["id"] == job["id"]
                cli_times.append((time.perf_counter() - begin) * 1000)
        assert full_reads, "The status sample missed the saturated queue"
        assert cli("stop_for_update")["error"]["code"] == "busy"
        assert cli("shutdown")["draining"]
        assert cli("status")["draining"]
        after_stop = cli("stage_import", {"path": str(source)})["error"]
        assert after_stop["code"] == "busy" and after_stop["retryable"]
        marked = cli("mark_job_read", {"id": accepted[0]})["error"]
        assert marked["code"] == "busy"
        wait_until(lambda: cli("status") == {"running": False}, seconds=90)
        assert cli("get_job", {"id": accepted[0]})["error"]["code"] == "stopped"
        first = cli("get_job", {"id": accepted[0]}, extra=("--start-if-stopped",))
        assert first["id"] == accepted[0]
        assert cli("status")["pid"] != start["pid"]
        jobs = [cli("get_job", {"id": job_id}) for job_id in accepted]
        succeeded = [j for j in jobs if j["state"] == "succeeded"]
        failed = [j for j in jobs if j["state"] == "failed"]
        assert succeeded and len(succeeded) + len(failed) == len(accepted), jobs
        assert all(j["result"]["file_count"] == 193 for j in succeeded)
        assert all(j["error"]["code"] == "busy" for j in failed), failed
        assert cli("snapshot")["maps"] == []
        report = {"package_files": 193, "package_bytes": sum(p.stat().st_size for p in source.iterdir()),
                  "submissions": 24, "accepted": len(accepted), "retryable_busy": len(rejected),
                  "staged": len(succeeded), "draft_quota_failures": len(failed), "survived_drain": len(jobs),
                  "read_samples_while_queue_full": full_reads, "baseline_status": timings(baseline),
                  "loaded_status": timings(loaded), "loaded_job_lookup": timings(progress_reads),
                  "loaded_cli_lookup_including_process_start": timings(cli_times)}
        print(json.dumps(report, indent=2), flush=True)
        assert report["loaded_status"]["p95_ms"] < 100 and report["loaded_job_lookup"]["p95_ms"] < 100
    finally:
        monitor.stdin.close()
        try:
            monitor.wait(timeout=6)
        except subprocess.TimeoutExpired:
            monitor.kill()
            monitor.wait()
        if cli("status").get("running"):
            cli("shutdown")
            wait_until(lambda: cli("status") == {"running": False}, seconds=90)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--bin", type=Path, required=True)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="rl-load-contract-") as folder:
        verify(args.bin.resolve(), Path(folder))

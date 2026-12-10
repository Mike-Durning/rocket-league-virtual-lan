"""Exercise paired event readers at capacity and after a real TCP reader stops consuming."""
import argparse
from bisect import bisect_right
from contextlib import ExitStack
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile
import time

from engine_load import timings
from layout_contract import digest
from on_demand_contract import wait_for
from paired_host import EventReader, PairedHost


def check_engine_capacity(host, folder, binaries, profile, assets, started):
    with ExitStack() as waiting:
        with ExitStack() as subscribers:
            for index in range(16):
                session = folder / f"host-{index}"
                session.mkdir()
                observer = PairedHost(binaries, profile, assets, session)
                subscribers.callback(observer.close)
                observer.start()
                assert EventReader(observer, subscribers).read() == "snapshot"
            reader = EventReader(host, waiting)
            assert reader.read() == "unavailable"
            events = json.loads(host.request("GET", "/api/status")[2])["events"]
            assert events["readers"] == 1 and not events["upstream_connected"], events
            assert host.submit("status")["Ok"]["pid"] == started["pid"]
        assert reader.read() == "snapshot" and reader.view["identity"] == started["identity"]
        after = json.loads(host.request("GET", "/api/status")[2])["events"]
        assert after["upstream_connected"] and after["upstream_sessions"] == events["upstream_sessions"] + 1
        assert host.submit("status")["Ok"]["pid"] == started["pid"]
    return {"occupied_engine_subscriptions": 16, "while_full": "unavailable",
            "after_release_on_same_reader": "snapshot", "engine_pid": started["pid"]}


def check_fanout(host, folder, started):
    def call(operation, arguments=None):
        return host.submit(operation, arguments)["Ok"]

    def job(operation, arguments):
        receipt = call(operation, arguments)

        def finished():
            record = call("get_job", {"id": receipt["job_id"]})
            assert record["state"] != "failed", record
            return record["result"] if record["state"] == "succeeded" else None

        return wait_for(finished)

    def counts():
        code, _, data = host.request("GET", "/api/status")
        assert code == 200
        return json.loads(data)["events"]

    def status_time():
        begin = time.perf_counter()
        status = call("status")
        elapsed = (time.perf_counter() - begin) * 1000
        assert status["pid"] == started["pid"] and not status["draining"], status
        return elapsed

    with ExitStack() as readers:
        fast = [EventReader(host, readers) for _ in range(2)]
        assert all(reader.read() == "snapshot" and reader.view["identity"] == started["identity"] for reader in fast)
        for number in range(64):
            source = folder / f"course-{number:03d}.udk"
            source.write_bytes(f"course fixture {number}\n".encode() * 8)
            draft = job("stage_import", {"path": str(source)})
            job("apply_import", {"id": draft["draft_id"], "revision": draft["revision"]})
        seeded = call("snapshot")
        assert len(seeded["maps"]) == 64
        for reader in fast:
            reader.through(seeded["revision"])
        baseline = timings([status_time() for _ in range(30)])
        slow = EventReader(host, readers, receive_buffer=16384)
        assert slow.read() == "snapshot" and len(slow.view["maps"]) == 64
        paused_at = time.perf_counter()
        with ExitStack() as extras:
            for _ in range(21):
                assert EventReader(host, extras).read() == "snapshot"
            at_capacity = counts()
            assert at_capacity == {"readers": 24, "upstream_connected": True, "upstream_sessions": 1}, at_capacity
            conn, rejected = host.open_request("GET", "/api/events")
            try:
                assert rejected.status == 429, rejected.status
            finally:
                rejected.close()
                conn.close()
            capacity_status = status_time()

        markers, samples = [], []
        for _ in range(256):
            settings = fast[0].view["settings"]
            theme = "light" if settings["frontend"]["theme"] == "dark" else "dark"
            change = job("set_appearance", {"revision": settings["frontend_revision"],
                         "theme": theme, "navigation": settings["frontend"]["navigation"]})
            revision = change["revision"]
            assert not markers or revision > markers[-1]
            for reader in fast:
                assert reader.through(revision)["settings"]["frontend"]["theme"] == theme
            markers.append(revision)
            samples.append(status_time())
        live = counts()
        assert live == {"readers": 3, "upstream_connected": True, "upstream_sessions": 1}, live
        with ExitStack() as reattached:
            new = EventReader(host, reattached)
            assert new.read() == "snapshot" and new.view["revision"] >= markers[-1]
        final = call("snapshot")
        paused_ms = round((time.perf_counter() - paused_at) * 1000)
        for reader in (*fast, slow):
            assert reader.through(final["revision"]) == final
        seen = {bisect_right(markers, rev) - 1 for rev in slow.revisions if rev >= markers[0]}
        assert len(seen) < len(markers), "The paused reader buffered every update; this run did not exercise coalescing"
        loaded = timings(samples)
        assert loaded["p95_ms"] < 100, loaded
        report = {"engine_pid": started["pid"], "initial_event": "snapshot", "seeded_maps": len(final["maps"]),
                  "at_capacity": at_capacity, "overflow_http_status": 429, "capacity_status_ms": round(capacity_status, 2),
                  "after_releasing_capacity": live, "replacement_reader_first_event": "snapshot",
                  "baseline_status": baseline, "loaded_status": loaded, "changes_seen_by_each_prompt_reader": len(markers),
                  "slow_reader": {"receive_buffer_bytes": slow.receive_buffer, "paused_ms": paused_ms,
                                  "changes_seen": len(seen), "changes_coalesced": len(markers) - len(seen),
                                  "bytes_received": slow.byte_count},
                  "final_revision_on_all_readers": final["revision"], "final_view_bytes": len(json.dumps(final).encode()),
                  "final_view_sha256": hashlib.sha256(json.dumps(final, sort_keys=True).encode()).hexdigest()}
    wait_for(lambda: counts()["readers"] == 0 and not counts()["upstream_connected"])
    return report


def verify(folder, binaries, assets):
    profile = folder / "profile"
    host = PairedHost(binaries, profile, assets, folder)

    def cli(operation):
        run = subprocess.run([binaries / "rl-cli.exe", "--profile", profile, operation],
                             capture_output=True, check=True, encoding="utf8", timeout=25)
        return json.loads(run.stdout)

    def stop():
        if cli("status").get("running"):
            cli("shutdown")
            wait_for(lambda: cli("status") == {"running": False})

    try:
        started = cli("start")
        host.start()
        code, _, wasm = host.request("GET", "/pkg/rl_desktop_bg.wasm")
        wasm_hash = hashlib.sha256(wasm).hexdigest()
        assert code == 200 and wasm[:4] == b"\0asm" and wasm_hash == digest(assets / "rl_desktop_bg.wasm")
        report = check_fanout(host, folder, started)
        report["engine_subscription_capacity"] = check_engine_capacity(host, folder, binaries, profile, assets, started)
        stop()
        with ExitStack() as stopped:
            assert EventReader(host, stopped).read() == "stopped"
            assert cli("status") == {"running": False}
        restarted = cli("start")
        with ExitStack() as reopened:
            reader = EventReader(host, reopened)
            assert reader.read() == "snapshot" and reader.view["identity"] == started["identity"]
            assert cli("status")["pid"] == restarted["pid"] != started["pid"]
        return {**report, "stopped_profile_first_event": "stopped", "externally_restarted_first_event": "snapshot",
                "restarted_pid": restarted["pid"], "served_wasm_sha256": wasm_hash,
                "preview_sha256": digest(binaries / "rl-preview.exe"), "engine_sha256": digest(binaries / "rl-engine.exe")}
    finally:
        host.close()
        stop()


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--bin", type=Path, required=True)
    parser.add_argument("--assets", type=Path, required=True)
    parser.add_argument("--report", type=Path, required=True)
    args = parser.parse_args()
    args.report.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="fanout-", dir=args.report.parent.resolve()) as directory:
        report = verify(Path(directory), args.bin.resolve(), args.assets.resolve())
    args.report.write_text(json.dumps(report, indent=2) + "\n", encoding="utf8")
    print(json.dumps(report, indent=2))

"""Exercise on-demand ownership through the paired frontend and a real stdio adapter."""
import _winapi
from concurrent.futures import ThreadPoolExecutor
from contextlib import contextmanager
import json
import subprocess
from threading import Barrier
import time

from engine_load import request as mcp_request


@contextmanager
def observe_exit(pid):
    # Waiting on Windows never attaches a client or refreshes the idle deadline.
    handle = _winapi.OpenProcess(_winapi.SYNCHRONIZE, False, pid)

    def exited(timeout_ms):
        return _winapi.WaitForSingleObject(handle, timeout_ms) == _winapi.WAIT_OBJECT_0

    try:
        yield exited
    finally:
        _winapi.CloseHandle(handle)


def wait_for(read, seconds=25):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        value = read()
        if value:
            return value
        time.sleep(.01)
    raise AssertionError(f"Timed out waiting for {read.__name__}")


def result(line):
    reply = json.loads(line)["result"]
    assert not reply["isError"], reply
    return reply["structuredContent"]


def write_course(source):
    source.mkdir()
    block = bytes(range(256)) * 256
    (source / "course.udk").write_bytes(block * 16)
    for i in range(1024):
        (source / f"asset-{i}.upk").write_bytes(block)


def recover_detached_import(profile, before, exited, started, receipt, cli, grace_seconds):
    drafts = profile / "cache" / "drafts"
    assert set(drafts.glob("*/draft.json")) == before, "Fixture finished before disconnection"
    disconnected = time.monotonic()

    def added_draft():
        added = set(drafts.glob("*/draft.json")) - before
        assert len(added) <= 1, added
        return next(iter(added), None)

    manifest = wait_for(added_draft, seconds=60)
    persisted = time.monotonic()
    assert exited((grace_seconds + 8) * 1000), "Engine remained running after its work and subscription ended"
    idle_exit = time.monotonic()
    assert time.time_ns() >= manifest.stat().st_mtime_ns + grace_seconds * 1_000_000_000, "Idle grace ended early"
    job = cli("get_job", {"id": receipt["job_id"]}, flags=("--start-if-stopped",))
    restored = cli("status")
    assert restored["identity"] == started["identity"] and restored["pid"] != started["pid"]
    assert job["id"] == receipt["job_id"] and job["state"] == "succeeded", job
    assert job["result"]["draft_id"] == manifest.parent.name and job["result"]["file_count"] == 1025
    draft = cli("inspect_draft", {"id": manifest.parent.name})
    assert draft["main_file"] == "course.udk" and draft["revision"] == job["result"]["revision"]
    return {"cli_wake_pid": restored["pid"], "same_identity_after_wake": True,
            "job_id": job["id"], "state_after_wake": job["state"], "draft": job["result"],
            "grace_seconds": grace_seconds,
            "detached_to_manifest_ms": round((persisted - disconnected) * 1000),
            "manifest_to_observed_exit_ms": round((idle_exit - persisted) * 1000)}


def verify_disconnect(profile, command, cli, submit, open_request, events):
    source = profile.parent / "disconnect-course"
    write_course(source)
    drafts = profile / "cache" / "drafts"
    before = set(drafts.glob("*/draft.json"))

    conn, stream = open_request("GET", "/api/events")
    adapter = subprocess.Popen([*command, "mcp"], stdin=subprocess.PIPE,
                               stdout=subprocess.PIPE, stderr=subprocess.PIPE, encoding="utf8")
    ready = Barrier(2, timeout=8)

    def start_frontend():
        ready.wait()
        return submit("start")["Ok"]

    def start_mcp():
        ready.wait()
        adapter.stdin.write(json.dumps(mcp_request(1, "start", {})) + "\n")
        adapter.stdin.flush()
        return result(adapter.stdout.readline())

    try:
        assert stream.status == 200 and json.loads(stream.readline())["kind"] == "stopped"
        with ThreadPoolExecutor(max_workers=2) as clients:
            frontend = clients.submit(start_frontend)
            mcp = start_mcp()
            frontend = frontend.result(timeout=20)
        assert frontend["pid"] == mcp["pid"] and frontend["identity"] == mcp["identity"]
        while True:
            event = json.loads(stream.readline())
            if event["kind"] == "snapshot":
                assert event["view"]["identity"] == mcp["identity"]
                break
        with observe_exit(mcp["pid"]) as exited:
            # The live frontend subscription must outlast the one-second grace and a two-second tick.
            assert not exited(3400), "Active frontend subscription lost its engine"
            stage = mcp_request(2, "stage_import", {"path": str(source)})
            reply, errors = adapter.communicate(json.dumps(stage) + "\n", timeout=25)
            assert adapter.returncode == 0, errors
            receipt = result(reply)
            stream.close()
            conn.close()

            def detached():
                state = events()
                return state if state["readers"] == 0 and not state["upstream_connected"] else None

            after_disconnect = wait_for(detached)
            recovered = recover_detached_import(profile, before, exited, mcp, receipt, cli, 1)
        return {"frontend": "paired loopback HTTP API", "frontend_start_pid": frontend["pid"],
                "mcp_start_pid": mcp["pid"], "mcp_exited": adapter.returncode == 0,
                "frontend_readers_after_disconnect": after_disconnect["readers"],
                "upstream_connected_after_disconnect": after_disconnect["upstream_connected"],
                "subscription_held_ms": 3400, **recovered}
    finally:
        stream.close()
        conn.close()
        if adapter.poll() is None:
            adapter.kill()
            adapter.communicate(timeout=8)


def verify_resident_release(profile, pid):
    path = profile / "engine.json"
    document = json.loads(path.read_text(encoding="utf8"))
    options = document["options"]
    assert options["resident"] and options["idle_seconds"] == 3
    with observe_exit(pid) as exited:
        assert not exited(4400), "Resident engine exited during inactivity"
        options["resident"] = False
        edited = path.with_suffix(".edit")
        edited.write_text(json.dumps(document), encoding="utf8")
        since = time.monotonic()
        edited.replace(path)
        assert exited(11000), "External change to on-demand mode did not release the engine"
        elapsed = time.monotonic() - since
        assert elapsed >= 3, "Engine reused time spent resident as part of its idle grace"
        return {"grace_seconds": 3, "resident_wait_ms": 4400,
                "edit_to_observed_exit_ms": round(elapsed * 1000)}

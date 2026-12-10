"""Verify idle wake, current and migrated profiles, and the four notification modes."""
import argparse
import json
from pathlib import Path
import subprocess
import tempfile
import time


def verify(binaries, folder):
    profile = folder / "profile"
    profile.mkdir()
    legacy = {"favorites": ["ab" * 32], "recent_maps": ["ab" * 32], "discord": False}
    previous = profile / "preferences.json"
    previous.write_text(json.dumps(legacy), encoding="utf8")
    command = [str(binaries / "rl-cli.exe"), "--profile", str(profile)]

    def call(operation, arguments=None, flags=()):
        run = subprocess.run(command + list(flags) + [operation, json.dumps(arguments or {})],
                             capture_output=True, encoding="utf8", timeout=25)
        assert run.stdout, (operation, run.stderr)
        return json.loads(run.stdout)

    def until(check, seconds=8):
        end = time.monotonic() + seconds
        while time.monotonic() < end:
            item = check()
            if item:
                return item
            time.sleep(0.04)
        raise AssertionError("An expected profile state was not observed")

    def job(receipt, outcome):
        def terminal():
            state = call("get_job", {"id": receipt["job_id"]})
            if state["state"] in ("queued", "running"):
                return None
            assert state["state"] == outcome, state
            return state
        return until(terminal)

    def set_options(**changes):
        settings = call("get_settings")
        options = {**settings["engine"], **changes}
        job(call("set_engine_options", {"revision": settings["engine_revision"], "options": options}),
            "succeeded")

    def unread(expected):
        until(lambda: call("snapshot")["unread_jobs"] == expected)

    def stopped():
        until(lambda: call("status") == {"running": False})

    try:
        started = call("start")
        engine_file = json.loads((profile / "engine.json").read_text(encoding="utf8"))
        assert engine_file["schema_version"] == 1 and engine_file["preferences"]["favorites"] == legacy["favorites"]
        assert json.loads(previous.read_text(encoding="utf8")) == legacy
        frontend = call("get_settings")["frontend"]
        assert frontend["schema_version"] == 1 and frontend["theme"] == "system"
        sample = folder / "rings.udk"
        sample.write_bytes(b"synchronized map" * 4096)
        good = job(call("stage_import", {"path": str(sample)}), "succeeded")
        bad = job(call("stage_import", {"path": str(folder / "missing.udk")}), "failed")
        unread(2)
        for mode, count in (("completed", 1), ("failed", 1), ("off", 0), ("all", 2)):
            set_options(notifications=mode)
            unread(count)
            history = {j["id"]: j for j in call("list_jobs")["jobs"]}
            assert history[good["id"]]["unread"] and history[bad["id"]]["unread"]
        assert call("mark_job_read", {"id": good["id"]})["read"]
        unread(1)
        set_options(notifications="completed")
        unread(0)
        set_options(notifications="failed", resident=False, idle_seconds=1)
        unread(1)
        # No polling of the engine during the grace period. Every native call is a real client.
        time.sleep(4.5)
        assert call("status") == {"running": False}
        assert call("get_job", {"id": good["id"]})["error"]["code"] == "stopped"
        retained = call("get_job", {"id": good["id"]}, flags=("--start-if-stopped",))
        assert retained["result"] == good["result"] and not retained["unread"]
        restarted = call("status")
        assert restarted["pid"] != started["pid"] and restarted["identity"] == started["identity"]
        assert call("get_job", {"id": bad["id"]})["unread"]
        unread(1)
        assert call("inspect_draft", {"id": good["result"]["draft_id"]})["name"] == "rings"
        assert json.loads(previous.read_text(encoding="utf8")) == legacy
        print("PASS legacy migration, four notification filters, retained history, idle exit and explicit CLI wake")
    finally:
        if call("status").get("running"):
            call("shutdown")
            stopped()


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--bin", type=Path, required=True)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="rl-lifecycle-") as directory:
        verify(args.bin.resolve(), Path(directory))

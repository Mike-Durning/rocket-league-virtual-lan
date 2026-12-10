"""Read older outcomes through the paired browser API, CLI and a fresh MCP adapter."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile

from engine_load import request
from on_demand_contract import wait_for
from paired_host import PairedHost


def verify(folder, binaries, assets):
    profile = folder / "profile"
    command = [binaries / "rl-cli.exe", "--profile", profile]
    host = PairedHost(binaries, profile, assets, folder)

    def cli(operation, args=None):
        return json.loads(subprocess.check_output([*command, operation, json.dumps(args or {})], timeout=15))

    def mcp(operation, args):
        packet = json.dumps(request(1, operation, args)) + "\n"
        proc = subprocess.run([*command, "mcp"], input=packet, capture_output=True,
                              encoding="utf8", timeout=15, check=True)
        return json.loads(proc.stdout)["result"]["structuredContent"]

    def browser(operation, args=None):
        reply = host.submit(operation, args)
        assert "Ok" in reply, (operation, reply)
        return reply["Ok"]

    def terminal(receipt):
        def read():
            job = browser("get_job", {"id": receipt["job_id"]})
            return job if job["state"] in ("failed", "succeeded") else None
        return wait_for(read)

    def comparable_page(cursor=None):
        args = {"cursor": cursor} if cursor is not None else {}
        page = browser("list_jobs", args)
        assert page == cli("list_jobs", args) == mcp("list_jobs", args)
        assert len(page["jobs"]) <= 32 and all("result" not in job for job in page["jobs"])
        return page

    def pages(first):
        found = [first]
        while cursor := found[-1].get("next_cursor"):
            assert len(found) < 4
            found.append(comparable_page(cursor))
        return found

    def ids(found, unread_only=False):
        ordered = [job["id"] for page in found for job in page["jobs"] if not unread_only or job["unread"]]
        assert len(ordered) == len(set(ordered)), "Duplicate job across pages"
        return set(ordered)

    def filter_notices(mode):
        settings = browser("get_settings")
        changed = browser("set_engine_options", {"revision": settings["engine_revision"],
                          "options": {**settings["engine"], "notifications": mode}})
        assert terminal(changed)["state"] == "succeeded"

    try:
        started = cli("start")
        host.start()
        assert browser("status")["pid"] == started["pid"]
        code, _, wasm = host.request("GET", "/pkg/rl_desktop_bg.wasm")
        digest = hashlib.sha256(wasm).hexdigest()
        assert code == 200 and wasm[:4] == b"\0asm"
        assert digest == hashlib.sha256((assets / "rl_desktop_bg.wasm").read_bytes()).hexdigest()
        sample = folder / "older-course.udk"
        sample.write_bytes(b"retained course" * 4096)
        oldest = terminal(cli("stage_import", {"path": str(sample)}))
        assert oldest["state"] == "succeeded" and oldest["unread"]
        missing = {"path": str(folder / "absent.udk")}
        eligible = {oldest["id"]}
        for _ in range(64):
            job = terminal(browser("stage_import", missing))
            assert job["state"] == "failed" and job["unread"]
            eligible.add(job["id"])
        assert len(eligible) == 65
        head = comparable_page()
        assert len(head["jobs"]) == 32 and oldest["id"] not in ids([head])
        newer = terminal(browser("stage_import", missing))
        assert newer["state"] == "failed"
        assert ids(pages(head)) == eligible, "A newer insertion shifted the continuation"
        eligible.add(newer["id"])

        modes = {"all": 66, "failed": 65, "off": 0, "completed": 1}
        for mode, expected in modes.items():
            filter_notices(mode)
            wait_for(lambda: browser("snapshot")["unread_jobs"] == expected)
            found = pages(comparable_page())
            assert ids(found, unread_only=True) == eligible
        assert len(found) == 3 and oldest["id"] in ids([found[-1]])
        cursor = found[-2]["next_cursor"]
        assert browser("get_job", {"id": oldest["id"]}) == oldest
        assert browser("mark_job_read", {"id": oldest["id"]}) == {"read": True}
        wait_for(lambda: browser("snapshot")["unread_jobs"] == 0)
        refreshed = comparable_page(cursor)
        assert ids([refreshed]) == ids([found[-1]])
        assert ids([refreshed], True) == ids([found[-1]], True) - {oldest["id"]}
        bad = host.submit("list_jobs", {"cursor": "not-a-history-cursor"})
        assert bad["Err"]["code"] == "invalid" and not bad["Err"]["retryable"]
        cli("shutdown")
        wait_for(lambda: cli("status") == {"running": False})
        assert host.submit("list_jobs", {"cursor": cursor})["Err"]["code"] == "stopped"
        restarted = cli("start")
        assert restarted["identity"] == started["identity"] and restarted["pid"] != started["pid"]
        assert comparable_page(cursor) == refreshed
        return {"wasm_sha256": digest, "page_sizes": [len(page["jobs"]) for page in found],
                "tray_counts": modes, "eligible_jobs": len(eligible), "oldest_id": oldest["id"],
                "older_cursor_survived_new_job": True, "read_state_survived_restart": True,
                "pages": found, "refreshed": refreshed}
    finally:
        host.close()
        if cli("status").get("running"):
            cli("shutdown")
            wait_for(lambda: cli("status") == {"running": False})


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin", required=True, type=Path)
    parser.add_argument("--assets", required=True, type=Path)
    parser.add_argument("--report", required=True, type=Path)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[2] / ".local/qualification"
    root.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="job-history-", dir=root) as temp:
        report = verify(Path(temp), args.bin.resolve(), args.assets.resolve())
    args.report.parent.mkdir(parents=True, exist_ok=True)
    args.report.write_text(json.dumps(report, indent=2) + "\n", encoding="utf8")
    print("PASS older jobs across paired API, CLI and MCP, four tray filters, concurrent insertion and restart")

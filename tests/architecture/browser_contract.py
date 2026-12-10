"""Check the paired HTTP boundary, passive reconnect, and independent event consumers."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile
import time

from argument_contract import verify_arguments
from client_parity import clients, compare_interfaces, verify_diagnostic_exports, verify_stopped_access
from browser_start_contract import verify_headless_first
from native_on_demand import verify_native_disconnect
from on_demand_contract import verify_disconnect, verify_resident_release
from paired_host import PairedHost
from review_replies import capture_reviews


def verify(binaries, assets, directory, native_report=None):
    directory = Path(directory)
    profile = directory / "profile"
    cli_exe = binaries / "rl-cli.exe"
    def cli(op, args=None, flags=()):
        run = subprocess.run([cli_exe,"--profile",profile,*flags,op,json.dumps(args or {})],
                             capture_output=True, check=True, text=True,timeout=15)
        return json.loads(run.stdout)
    def finished(receipt):
        for _ in range(100):
            job=cli("get_job",{"id":receipt["job_id"]})
            if job["state"]=="succeeded": return job["result"]
            assert job["state"]!="failed",job
            time.sleep(0.03)
        raise AssertionError("job timed out")
    def wait_stopped():
        for _ in range(100):
            if cli("status")=={"running":False}: return
            time.sleep(0.05)
        raise AssertionError("engine still running")
    # Start in tray mode so this unattended test never needs the network driver or game.
    cli("start")
    settings=cli("get_settings")
    options=dict(settings["engine"],start_tray_only=True)
    configured = cli("set_engine_options", {"revision": settings["engine_revision"], "options": options})
    finished(configured)
    cli("shutdown")
    wait_stopped()
    host = PairedHost(binaries, profile, assets, directory)
    readers=[]
    def close_readers():
        for connection, response in readers:
            response.close()
            connection.close()
        readers.clear()
    try:
        host.start()
        open_request, request, submit = host.open_request, host.request, host.submit
        served_hashes = {}
        for filename in ("rl_desktop.js", "rl_desktop_bg.wasm"):
            status, _, content = request("GET", f"/pkg/{filename}")
            assert status == 200 and content == (assets / filename).read_bytes(), filename
            served_hashes[filename] = hashlib.sha256(content).hexdigest()
        print("PASS the paired host served the selected JavaScript and WebAssembly package byte for byte")
        def stream():
            conn,response=open_request("GET","/api/events");readers.append((conn,response))
            assert response.status==200
            return response
        verify_arguments([cli_exe, "--profile", profile], request)
        interfaces = clients([cli_exe, "--profile", profile], submit)
        verify_stopped_access(interfaces, directory)
        startup_report = verify_headless_first(binaries, profile, submit, configured["job_id"])
        print("PASS explicit browser Start attached the MCP-started engine and kept one tray-only shell")
        first,slow=stream(),stream()
        assert all(json.loads(r.readline())["kind"]=="stopped" for r in (first,slow))
        assert cli("status")=={"running":False}
        with ThreadPoolExecutor(2) as pool:
            starts=list(pool.map(lambda _:submit("start")["Ok"], range(2)))
        assert starts[0]["pid"]==starts[1]["pid"]==cli("status")["pid"]
        def until(reader, predicate):
            while True:
                event=json.loads(reader.readline())
                if predicate(event):return event
        active=until(first,lambda e:e["kind"]=="snapshot")["view"]
        assert active["identity"]==starts[0]["identity"]
        counts=json.loads(request("GET","/api/status")[2])["events"]
        assert counts["readers"]==2 and counts["upstream_sessions"]==1 and counts["upstream_connected"],counts
        sample=directory/"rings.udk";sample.write_bytes(b"browser fixture" * 4096)
        draft=finished(submit("stage_import",{"path":str(sample)})["Ok"])
        apply_job=cli("apply_import",{"id":draft["draft_id"],"revision":draft["revision"]})
        applied=finished(apply_job)
        contains=lambda e:e["kind"]=="snapshot" and any(m["id"]==applied["map_id"] for m in e["view"]["maps"])
        until(first,contains)
        until(slow,contains)
        initial_settings=cli("get_settings")
        def observe_appearance(reader, theme, navigation):
            def matches(event):
                if event["kind"]!="snapshot": return False
                document=event["view"]["settings"]["frontend"]
                return document["theme"]==theme and document["navigation"]==navigation
            return until(reader,matches)["view"]["settings"]
        navigation=initial_settings["frontend"]["navigation"]
        reordered=navigation[1:]+navigation[:1]
        finished(submit("set_appearance",{"revision":initial_settings["frontend_revision"],
                                          "theme":"light","navigation":reordered})["Ok"])
        observed=observe_appearance(first,"light",reordered)
        assert cli("get_settings")["frontend"]==observed["frontend"]
        assert observed["frontend"]["window"]==initial_settings["frontend"]["window"]
        finished(cli("set_appearance",{"revision":observed["frontend_revision"],
                                       "theme":"dark","navigation":navigation}))
        observe_appearance(first,"dark",navigation)
        observe_appearance(slow,"dark",navigation)
        compare_interfaces(interfaces, apply_job["job_id"])
        verify_diagnostic_exports(interfaces, directory)
        review_exchanges = capture_reviews(directory, submit, cli, finished)
        review_exchanges["engine"] = {key: starts[0][key] for key in ("api_version", "pid", "profile")}
        cli("shutdown")
        until(first,lambda e:e["kind"]=="stopped")
        wait_stopped()
        replacement=stream()
        assert json.loads(replacement.readline())["kind"]=="stopped"
        assert submit("status")=={"Ok":{"running":False}}
        print("PASS: paired origin, passive open and reconnect, raced Start, one upstream for two readers, slow reader recovery, shared import, bidirectional theme and page order, desktop-only placement and missing-job error")
        print("PASS: CLI, MCP and paired browser API return the same settings and durable job, reject invalid page order, preserve state and enforce native-only placement")
        close_readers()
        def set_policy(**changes):
            settings = cli("get_settings")
            options = {**settings["engine"], **changes}
            receipt = cli("set_engine_options", {"revision": settings["engine_revision"], "options": options})
            finished(receipt)
            return receipt

        cli("start")
        set_policy(resident=False, idle_seconds=1)
        cli("shutdown")
        wait_stopped()
        def events():
            return json.loads(request("GET", "/api/status")[2])["events"]

        report = verify_disconnect(profile, [cli_exe, "--profile", profile], cli, submit, open_request, events)
        set_policy(resident=True, idle_seconds=3)
        report["external_policy_edit"] = verify_resident_release(profile, report["cli_wake_pid"])
        print("PASS: simultaneous paired frontend and MCP start, subscription keepalive, completion after disconnect, CLI wake and external idle policy change")
        if native_report:
            native = verify_native_disconnect(binaries, profile, cli, submit, events, set_policy, wait_stopped)
            native["paired_assets_sha256"] = served_hashes
            native_report.write_text(json.dumps(native, indent=2) + "\n", encoding="utf8")
            print("PASS native WGPU and MCP started one engine, disconnected during import, and CLI and paired API recovered the job")
        return report, startup_report, review_exchanges
    finally:
        close_readers()
        try:
            subprocess.run([binaries/"rl-desktop.exe", "--profile", profile, "--exit-shell"],
                           timeout=40, check=True)
        finally:
            host.close()
            if cli("status").get("running"):
                cli("shutdown")
                wait_stopped()


if __name__=="__main__":
    parser=argparse.ArgumentParser()
    parser.add_argument("--bin",type=Path,required=True)
    parser.add_argument("--assets",type=Path,required=True)
    parser.add_argument("--lifecycle-report", type=Path)
    parser.add_argument("--startup-report", type=Path)
    parser.add_argument("--review-report", type=Path)
    parser.add_argument("--native-lifecycle-report", type=Path)
    args=parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="rl-browser-contract-") as path:
        report, startup, reviews = verify(args.bin.resolve(),args.assets.resolve(),path,args.native_lifecycle_report)
        if args.lifecycle_report:
            args.lifecycle_report.write_text(json.dumps(report, indent=2) + "\n", encoding="utf8")
        if args.startup_report:
            args.startup_report.write_text(json.dumps(startup, indent=2) + "\n", encoding="utf8")
        if args.review_report:
            args.review_report.write_text(json.dumps(reviews, indent=2) + "\n", encoding="utf8")

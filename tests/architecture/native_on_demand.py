"""Foundation check 7 through the Windows frontend, stdio MCP and paired browser API."""
from concurrent.futures import ThreadPoolExecutor
import json
import subprocess
from threading import Barrier
import time

from browser_start_contract import profile_roles
from engine_load import request
from on_demand_contract import observe_exit, recover_detached_import, result, wait_for, write_course
from private_desktop import PrivateDesktop


def verify_native_disconnect(binaries, profile, cli, submit, events, set_policy, wait_stopped):
    desktop_exe = binaries / "rl-desktop.exe"
    subprocess.run([desktop_exe, "--profile", profile, "--exit-shell"], check=True, timeout=40)
    cli("start")
    grace_seconds = 5
    config_job = set_policy(resident=False, idle_seconds=grace_seconds, start_tray_only=False)
    cli("shutdown")
    wait_stopped()
    job_id = config_job["job_id"]
    empty = {"engine": [], "shell": [], "graphics": []}
    wait_for(lambda: profile_roles(binaries, profile, job_id) == empty)
    assert submit("status") == {"Ok": {"running": False}}
    source = profile.parent / "native-disconnect-course"
    write_course(source)
    before = set((profile / "cache" / "drafts").glob("*/draft.json"))
    marker = profile.parent / "native-connected"
    command = [binaries / "rl-cli.exe", "--profile", profile, "mcp"]

    with PrivateDesktop() as desktop, subprocess.Popen(
        command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, encoding="utf8"
    ) as adapter, ThreadPoolExecutor(max_workers=2) as clients:
        barrier = Barrier(2, timeout=10)
        def start_native():
            barrier.wait()
            issued = time.perf_counter_ns()
            pid = desktop.launch_shell([desktop_exe, "--profile", profile, "--health-file", marker])
            return issued, pid

        def start_mcp():
            barrier.wait()
            assert not marker.exists(), "Native frontend was already connected before MCP started"
            issued = time.perf_counter_ns()
            adapter.stdin.write(json.dumps(request(1, "start", {})) + "\n")
            adapter.stdin.flush()
            return issued, result(adapter.stdout.readline()), time.perf_counter_ns()

        try:
            native = clients.submit(start_native)
            mcp_start, engine, mcp_ready = clients.submit(start_mcp).result(timeout=25)
            native_start, shell_pid = native.result(timeout=10)
            assert native_start <= mcp_ready, "The engine had already started before the frontend ran"
            wait_for(marker.exists, seconds=30)
            title = f"RL LAN Companion — {profile.name}"
            window = wait_for(lambda: desktop.visible_window(title))
            roles = profile_roles(binaries, profile, job_id)
            assert roles == {"engine": [engine["pid"]], "shell": [shell_pid], "graphics": [window["pid"]]}, roles
            browser_status = submit("status")["Ok"]
            assert (browser_status["pid"], browser_status["identity"]) == (engine["pid"], engine["identity"])
            held_ms = (grace_seconds + 3) * 1000
            with observe_exit(window["pid"]) as graphics_exited, observe_exit(engine["pid"]) as engine_exited:
                assert not engine_exited(held_ms), "On-demand engine exited with the native frontend connected"
                stage = request(2, "stage_import", {"path": str(source)})
                reply, errors = adapter.communicate(json.dumps(stage) + "\n", timeout=25)
                assert adapter.returncode == 0, errors
                receipt = result(reply)
                desktop.disconnect_shell()
                assert graphics_exited(10000), "The graphics child did not exit after losing its shell"
                readers = events()
                assert readers["readers"] == 0 and not readers["upstream_connected"], readers
                recovered = recover_detached_import(profile, before, engine_exited, engine, receipt, cli, grace_seconds)
            paired_job = submit("get_job", {"id": receipt["job_id"]})["Ok"]
            assert paired_job == cli("get_job", {"id": receipt["job_id"]})
            assert paired_job["result"] == recovered["draft"] and paired_job["state"] == "succeeded"
            return {"check": 7, "frontend": "Windows WGPU window on private desktop", "initial_processes": empty,
                    "request_start_difference_ms": round(abs(native_start - mcp_start) / 1_000_000, 2),
                    "both_requests_to_mcp_reply_ms": round((mcp_ready - max(native_start, mcp_start)) / 1_000_000, 2),
                    "mcp_start_pid": engine["pid"], "paired_status_pid": browser_status["pid"],
                    "connected_processes": roles, "connected_window": window, "connected_frame": marker.is_file(),
                    "subscription_held_ms": held_ms, "shell_and_graphics_exited": True,
                    "mcp_exited": adapter.returncode == 0, "paired_event_readers": readers["readers"],
                    **recovered, "paired_job_matches_cli": True}
        finally:
            if adapter.poll() is None:
                adapter.kill()

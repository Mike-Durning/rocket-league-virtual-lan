"""Exercise the real resident shell and graphics window with the paired headless engine."""
import argparse
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
import uuid

from browser_start_contract import profile_roles
from native_window import NativeWindow, PhysicalPixels, centered, verify_default_fit, wait_geometry
from on_demand_contract import observe_exit, wait_for, write_course
from paired_host import PairedHost
from private_desktop import PrivateDesktop


def controls(desktop, window, directory, action="read", engine="either"):
    output = directory / f"appearance-{uuid.uuid4().hex}.json"
    probe = Path(__file__).with_name("native_appearance.ps1")
    command = [shutil.which("powershell.exe"), "-NoLogo", "-NoProfile", "-NonInteractive",
               "-WindowStyle", "Hidden", "-File", probe, "-Window", str(window.handle()),
               "-GraphicsPid", str(window.pid), "-Title", window.title, "-Action", action, "-Engine", engine,
               "-ResultFile", output]
    code = desktop.run_command(command, timeout_ms=25000)
    result = json.loads(output.read_text(encoding="utf-8-sig"))
    assert code == 0 and result["graphics_pid"] == window.pid, result
    return result


def verify(binaries, assets, directory):
    profile, marker = directory / "WindowReview", directory / "connected"
    exe = binaries / "rl-desktop.exe"
    title = f"RL LAN Companion — {profile.name}"
    host = PairedHost(binaries, profile, assets, directory)
    course = directory / "window-course"
    write_course(course)

    def call(operation, args=None):
        reply = host.submit(operation, args)
        assert "Ok" in reply, (operation, reply)
        return reply["Ok"]

    def completed(receipt):
        def terminal():
            job = call("get_job", {"id": receipt["job_id"]})
            if job["state"] in ("queued", "running"):
                return None
            assert job["state"] == "succeeded", job
            return job
        return wait_for(terminal, seconds=60)

    try:
        host.start()
        assert call("status") == {"running": False}
        with PrivateDesktop() as desktop, PhysicalPixels():
            shell = desktop.launch_shell([exe, "--profile", profile, "--health-file", marker])
            try:
                def window():
                    return NativeWindow(wait_for(lambda: desktop.visible_window(title)))

                def activate():
                    assert desktop.run_command([exe, "--profile", profile]) == 76

                wait_for(marker.exists, seconds=40)
                first = window()
                initial = wait_geometry(first, centered, "center on initial open")
                verify_default_fit(initial)
                engine = call("status")
                assert engine["running"] and call("get_settings")["engine"]["resident"]
                # Establish a distinct browser-selected theme and observe it on the actual native controls.
                settings = call("get_settings")
                original = settings["frontend"]["navigation"]
                browser_order = original[1:] + original[:1]
                completed(call("set_appearance", {"revision": settings["frontend_revision"],
                          "theme": "dark", "navigation": browser_order}))
                incoming = controls(desktop, first, directory, engine="running")
                assert incoming["theme"] == "dark" and incoming["navigation"] == browser_order, incoming
                assert controls(desktop, first, directory, "light")["theme"] == "light"
                outgoing = controls(desktop, first, directory, "move-first-down")
                native_order = [browser_order[1], browser_order[0], *browser_order[2:]]
                assert outgoing["navigation"] == native_order
                shared = call("get_settings")["frontend"]
                assert shared["theme"] == "light" and shared["navigation"] == native_order, shared
                print("PASS native controls and the paired API exchanged theme and page order in both directions", flush=True)

                scale = initial["dpi"] / 96
                left, top, right, bottom = initial["work_area_px"]
                target = [min(round(780 * scale), right - left - 32),
                          min(round(460 * scale), bottom - top - 68)]
                assert target != initial["client_px"], (target, initial)
                first.resize_client(*target)
                resized = wait_geometry(first, lambda state: state["client_px"] == target, "resize")
                def saved_size():
                    placement = call("get_settings")["frontend"]["window"]
                    return placement if placement and all(abs(v * scale - t) <= 1
                        for v, t in zip([placement["width"], placement["height"]], target)) else None
                saved = wait_for(saved_size)
                first.minimize()
                wait_geometry(first, lambda state: state["minimized"], "minimize")
                activate()
                warm = wait_geometry(first, lambda state: not state["minimized"], "restore warm window")
                assert warm["client_px"] == target and window().pid == first.pid
                first.maximize()
                wait_geometry(first, lambda state: state["maximized"], "maximize")
                with observe_exit(first.pid) as exited:
                    staged = call("stage_import", {"path": str(course)})
                    first.close()
                    assert exited(15000), "Window close retained the graphics process"
                job = completed(staged)
                assert job["result"]["file_count"] == 1025
                closed = profile_roles(binaries, profile, job["id"])
                assert closed == {"engine": [engine["pid"]], "shell": [shell], "graphics": []}, closed
                print("PASS closing the maximized window released graphics and kept the accepted import", flush=True)

                call("shutdown")
                wait_for(lambda: call("status") == {"running": False})
                activate()
                reopened = window()
                assert reopened.pid != first.pid
                restored = wait_geometry(reopened, lambda s: centered(s) and
                    all(abs(a-b) <= 1 for a, b in zip(s["client_px"], target)), "offline restore")
                offline = controls(desktop, reopened, directory, engine="stopped")
                assert offline["theme"] == "light" and offline["navigation"] == native_order and call("status") == {"running": False}
                reopened.maximize()
                wait_geometry(reopened, lambda s: s["maximized"], "maximize before reset")
                assert controls(desktop, reopened, directory, "reset")["theme"] == "light"
                reset = wait_geometry(reopened, lambda s: centered(s) and
                    all(abs(a-b) <= 1 for a, b in zip(s["client_px"], initial["client_px"])), "offline reset")
                assert call("status") == {"running": False}
                verify_default_fit(reset)
                wake = subprocess.run([binaries / "rl-cli.exe", "--profile", profile, "--start-if-stopped",
                                      "get_job", json.dumps({"id": job["id"]})],
                                      capture_output=True, encoding="utf8", check=True, timeout=20)
                assert json.loads(wake.stdout) == job and call("get_job", {"id": job["id"]}) == job
                resumed = call("status")
                assert resumed["pid"] != engine["pid"] and resumed["identity"] == engine["identity"]
                assert controls(desktop, reopened, directory, engine="running")["theme"] == "light"
                unavailable = reopened.move_beyond_displays()
                away = wait_geometry(reopened, lambda s: s["outer_px"][:2] == unavailable, "move outside displays")
                def saved_origin():
                    placement = call("get_settings")["frontend"]["window"]
                    return placement if placement and [placement["x"], placement["y"]] == unavailable else None
                offscreen = wait_for(saved_origin)
                with observe_exit(reopened.pid) as closed_offscreen:
                    reopened.close()
                    assert closed_offscreen(15000)
                call("shutdown")
                wait_for(lambda: call("status") == {"running": False})
                activate()
                fallback = window()
                recovered = wait_geometry(fallback, centered, "center with saved origin outside all displays")
                recovered_controls = controls(desktop, fallback, directory, engine="stopped")
                assert recovered_controls["theme"] == "light" and recovered_controls["navigation"] == native_order
                fallback.resize_client(*target)
                wait_geometry(fallback, lambda s: s["client_px"] == target, "resize the recovered window")
                assert call("status") == {"running": False}
                with observe_exit(shell) as shell_exited, observe_exit(fallback.pid) as graphics_exited:
                    assert desktop.run_command([exe, "--profile", profile, "--exit-shell"]) == 0
                    assert graphics_exited(15000) and shell_exited(15000)
                assert call("status") == {"running": False}
                return {"initial": initial, "resized": resized, "warm_activation": warm, "saved": saved,
                        "after_window_close": closed, "offline_reopen": restored, "offline_controls": offline,
                        "browser_to_native": incoming, "native_to_browser": shared,
                        "offline_reset": reset, "engine_pid": engine["pid"], "restarted_engine_pid": resumed["pid"],
                        "outside_attached_displays": {"window": away, "saved": offscreen},
                        "offline_recovered_window": recovered, "recovered_resizable": True,
                        "job_id": job["id"], "draft": job["result"], "paired_job_matches_cli": True,
                        "activation": "profile shell activation", "exit": "explicit shell Exit"}
            finally:
                if not desktop.wait_shell(0):
                    desktop.run_command([exe, "--profile", profile, "--exit-shell"])
                    assert desktop.wait_shell(15000), "Fixture shell did not release its window"
    finally:
        try:
            if host.cookie and call("status").get("running"):
                call("shutdown")
                wait_for(lambda: call("status") == {"running": False})
        finally:
            host.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--bin", required=True, type=Path)
    parser.add_argument("--assets", required=True, type=Path)
    parser.add_argument("--report", required=True, type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="rl-window-contract-") as folder:
        result = verify(args.bin.resolve(), args.assets.resolve(), Path(folder))
    args.report.write_text(json.dumps(result, indent=2) + "\n", encoding="utf8")
    print("PASS offline native theme, normal size, reset, warm activation, job recovery and shell Exit")

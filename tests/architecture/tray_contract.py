"""Exercise a disposable profile via its registered Windows Explorer notification icon."""
import argparse
import ctypes as ct
from ctypes import wintypes as w
import hashlib
import json
from pathlib import Path
import platform
import subprocess
import tempfile

from native_window import NativeWindow, PhysicalPixels, wait_geometry
from on_demand_contract import observe_exit, wait_for
from private_desktop import InputDesktop, bind, user, window_owner
from tray_badge_capture import capture_badge, gallery


def tray_control(shell, expected, action="Read", button_id=None):
    label = "RL LAN Companion" + (f" · {expected} unread" if expected else "")
    probe = Path(__file__).with_name("tray_controls.ps1")
    selection = ["-ButtonId", button_id] if button_id else []
    result = subprocess.run(["powershell.exe", "-NoLogo", "-NoProfile", "-NonInteractive", "-File", probe,
                             "-ShellPid", str(shell), "-ExpectedLabel", label, "-Action", action, *selection],
                            capture_output=True, encoding="utf8", errors="replace", timeout=22,
                            creationflags=subprocess.CREATE_NO_WINDOW)
    assert result.returncode == 0, result.stderr
    reply = json.loads(result.stdout)
    assert reply["shell_pid"] == shell and reply["label"].endswith(label)
    if action != "Read":
        assert reply["menu_item"] == f"{action} companion"
    return reply


def verify(binaries, directory):
    profile = directory / directory.name
    exe = binaries / "rl-desktop.exe"
    marker = directory / "tray-ready"
    source = directory / "tray-course.udk"
    source.write_bytes(b"tray notification fixture\n" * 256)

    def call(name, args=None):
        run = subprocess.run([binaries / "rl-cli.exe", "--profile", profile, name, json.dumps(args or {})],
                             capture_output=True, check=True, encoding="utf8", timeout=25)
        return json.loads(run.stdout)

    def job(name, args, expected):
        receipt = call(name, args)
        def finished():
            record = call("get_job", {"id": receipt["job_id"]})
            if record["state"] in ("queued", "running"):
                return None
            assert record["state"] == expected, record
            return record
        return wait_for(finished)

    def change_filter(value):
        settings = call("get_settings")
        options = {**settings["engine"], "notifications": value}
        job("set_engine_options", {"options": options, "revision": settings["engine_revision"]}, "succeeded")

    foreground_window = bind(user, "GetForegroundWindow", w.HWND)
    restore_foreground = bind(user, "SetForegroundWindow", w.BOOL, w.HWND)
    with PhysicalPixels(), InputDesktop() as desktop:
        original = foreground_window()
        shell = desktop.launch_shell([exe, "--profile", profile, "--tray-only", "--health-file", marker])
        owned = {shell}
        def window():
            record = wait_for(lambda: desktop.visible_window("RL LAN Companion — " + profile.name))
            owned.add(record["pid"])
            return NativeWindow(record)
        try:
            wait_for(marker.exists)
            engine = call("status")["pid"]
            assert desktop.visible_window("RL LAN Companion — " + profile.name) is None
            good = job("stage_import", {"path": str(source)}, "succeeded")
            bad = [job("stage_import", {"path": str(directory / "absent.udk")}, "failed") for _ in range(9)]
            unread = {good["id"], *(j["id"] for j in bad)}
            assert len(unread) == 10
            observed, images = {}, {}
            for mode, count in (("all", 10), ("completed", 1), ("failed", 9), ("off", 0)):
                change_filter(mode)
                wait_for(lambda: call("snapshot")["unread_jobs"] == count)
                info = tray_control(shell, count, button_id=observed["all"]["button_id"] if observed else None)
                owned.add(info["explorer_pid"])
                image = capture_badge(info["bounds"], count)
                images[mode] = image
                history = {j["id"] for j in call("list_jobs")["jobs"] if j["unread"]}
                assert history == unread
                rendered = "9+" if count > 9 else str(count) if count else "plain"
                observed[mode] = {**info, "engine_count": count, "observed_glyph": rendered,
                                  "unread_in_history": len(history),
                                  "icon_sha256": hashlib.sha256(image.tobytes()).hexdigest()}
            assert len({row["icon_sha256"] for row in observed.values()}) == 4
            change_filter("all")
            button_id = observed["all"]["button_id"]
            first_open = tray_control(shell, 10, "Open", button_id)
            first = window()
            first.minimize()
            wait_geometry(first, lambda s: s["minimized"], "minimize")
            warm_open = tray_control(shell, 10, "Open", button_id)
            wait_geometry(first, lambda s: not s["minimized"], "warm tray open")
            assert window().pid == first.pid
            with observe_exit(first.pid) as closed:
                first.close()
                assert closed(15000)
            assert call("status")["pid"] == engine and call("get_job", {"id": good["id"]}) == good
            cold_open = tray_control(shell, 10, "Open", button_id)
            second = window()
            assert second.pid != first.pid
            with observe_exit(shell) as shell_exited, observe_exit(second.pid) as graphics_exited:
                menu_exit = tray_control(shell, 10, "Exit", button_id)
                assert shell_exited(20000) and graphics_exited(15000)
            assert call("status") == {"running": False}
            report = {"windows": platform.version(), "shell_pid": shell, "engine_pid": engine, "filters": observed,
                      "first_open": first_open, "warm_open": warm_open, "first_graphics_pid": first.pid,
                      "pid_after_minimize": first.pid, "saved_job_after_close": good["id"], "cold_open": cold_open,
                      "reopened_graphics_pid": second.pid, "exit": menu_exit,
                      "after_exit": {"shell": "exited", "graphics": "exited", "engine": "stopped"}}
            return report, images
        finally:
            try:
                if not desktop.wait_shell(0):
                    desktop.run_command([exe, "--profile", profile, "--exit-shell"])
                    assert desktop.wait_shell(20000)
            finally:
                desktop.disconnect_shell()
                current, owner = foreground_window(), w.DWORD()
                if current:
                    window_owner(current, ct.byref(owner))
                if original and (not current or owner.value in owned):
                    restore_foreground(original)
                if call("status").get("running"):
                    call("shutdown")
                    wait_for(lambda: call("status") == {"running": False})


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin", type=Path, required=True)
    parser.add_argument("--evidence", type=Path, required=True)
    args = parser.parse_args()
    args.evidence.mkdir(parents=True, exist_ok=True)
    parent = Path(__file__).resolve().parents[2] / ".local" / "qualification"
    parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="TrayReview-", dir=parent) as folder:
        report, images = verify(args.bin.resolve(), Path(folder))
    for binary in ("rl-desktop.exe", "rl-engine.exe"):
        with (args.bin / binary).open("rb") as file:
            report[binary + "_sha256"] = hashlib.file_digest(file, "sha256").hexdigest()
    for mode, image in images.items():
        image.save(args.evidence / f"tray-{mode}.png")
    gallery({f"{mode.title()} ({report['filters'][mode]['engine_count']})": icon
             for mode, icon in images.items()}, args.evidence / "tray-badges.png")
    (args.evidence / "tray.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf8")
    print("PASS Explorer filters, unread history, tray Open, warm restore, cold reopen and tray Exit")

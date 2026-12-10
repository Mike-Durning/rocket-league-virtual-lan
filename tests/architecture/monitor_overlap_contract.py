"""Reopen a window spanning two real monitors with the fixture engine stopped."""
import argparse
from contextlib import contextmanager
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile

from monitor_change_contract import displays
from native_window import NativeWindow, PhysicalPixels, centered, checked, set_position, wait_geometry
from native_window_contract import controls
from on_demand_contract import observe_exit, wait_for
from private_desktop import PrivateDesktop


def crossing(monitors):
    for target in monitors:
        for neighbor in monitors:
            for axis in (0, 1):
                cross = 1 - axis
                boundary = target["bounds"][axis]
                if neighbor["bounds"][axis + 2] != boundary:
                    continue
                start = max(target["work_area"][cross], neighbor["work_area"][cross])
                end = min(target["work_area"][cross + 2], neighbor["work_area"][cross + 2])
                if end <= start:
                    continue
                point = [0, 0]
                point[axis] = boundary - 40
                point[cross] = start + min(124, (end - start) // 3)
                return target, point
    raise ValueError("This check needs two adjacent Windows displays with overlapping work areas")


def call(binaries, profile, operation):
    return json.loads(subprocess.check_output([binaries / "rl-cli.exe", "--profile", profile, operation],
                                              timeout=20))


@contextmanager
def fixture_shell(directory, binaries, profile, marker_name, *options):
    marker = directory / marker_name
    command = [binaries / "rl-desktop.exe", "--profile", profile]
    with PrivateDesktop() as desktop:
        desktop.launch_shell([*command, "--health-file", marker, *options])
        try:
            wait_for(marker.exists, seconds=45)
            yield desktop, command
        finally:
            try:
                if not desktop.wait_shell(0):
                    desktop.run_command([*command, "--exit-shell"])
                    assert desktop.wait_shell(20000), "Fixture shell did not exit"
            finally:
                if call(binaries, profile, "status").get("running"):
                    call(binaries, profile, "shutdown")
                    wait_for(lambda: call(binaries, profile, "status") == {"running": False})


def verify(directory, writer, reader):
    profile = directory / "WindowEdge"
    title = "RL LAN Companion — " + profile.name

    def window(desktop):
        return NativeWindow(wait_for(lambda: desktop.visible_window(title)))

    with PhysicalPixels():
        screens = displays()
        target, origin = crossing(screens)
        with fixture_shell(directory, writer, profile, "writer-ready") as (desktop, _):
            first = window(desktop)
            initial = controls(desktop, first, directory, engine="running")
            wait_geometry(first, centered, "initial window")
            checked(set_position(first.handle(), None, *origin, 0, 0, 0x4015))
            moved = wait_geometry(first, lambda g: g["outer_px"][:2] == origin, "position at display boundary")
            scale = moved["dpi"] / 96
            size = [round(780 * scale), round(460 * scale)]
            first.resize_client(*size)
            before = wait_geometry(first, lambda g: g["client_px"] == size, "resized crossing window")
            assert before["work_area_px"] == target["work_area"], before

            def saved_window():
                value = call(writer, profile, "get_settings")["frontend"]["window"]
                if value and all(abs(value[key] - pos) <= 1 for key, pos in zip(("x", "y"), origin)):
                    if [value["width"], value["height"]] == [780, 460]:
                        return value

            saved = wait_for(saved_window)
            with observe_exit(first.pid) as closed:
                first.close()
                assert closed(20000)

        rows = (profile / "desktop-ui.ron").read_text(encoding="utf8").splitlines()
        entry = next(row for row in rows if row.lstrip().startswith('"companion.appearance.v1":'))
        encoded, _ = json.JSONDecoder().raw_decode(entry.split(":", 1)[1].lstrip())
        prefs = json.loads(encoded)
        assert prefs["window"] == saved
        measured = prefs.get("outer_size_px")
        if measured is not None or writer == reader:
            x, y, right, bottom = before["outer_px"]
            assert measured == [right - x, bottom - y], (measured, before)

        # A tray-only start leaves the writer's saved window intact.
        with fixture_shell(directory, reader, profile, "reader-ready", "--tray-only") as (desktop, command):
            assert desktop.visible_window(title) is None
            call(reader, profile, "shutdown")
            wait_for(lambda: call(reader, profile, "status") == {"running": False})
            assert desktop.run_command(command) == 76
            reopened = window(desktop)
            offline = controls(desktop, reopened, directory, engine="stopped")
            after = wait_geometry(reopened, centered, "reopen without an engine")
            assert after["work_area_px"] == before["work_area_px"], (before, after)
            assert all(abs(a - b) <= 1 for a, b in zip(after["client_px"], size)), after
            assert offline["theme"] == initial["theme"] and call(reader, profile, "status") == {"running": False}
        assert displays() == screens, "The Windows display setup changed during this check"
    report = {"displays": screens, "saved": saved, "saved_outer_size_px": measured, "before": before, "offline_reopen": after,
              "same_monitor": True, "engine": "stopped", "theme": offline["theme"]}
    for key, binaries in (("writer_sha256", writer), ("reader_sha256", reader)):
        with (binaries / "rl-desktop.exe").open("rb") as executable:
            report[key] = hashlib.file_digest(executable, "sha256").hexdigest()
    return report


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin", required=True, type=Path)
    parser.add_argument("--saved-by", type=Path, help="Directory of a previous build to save the window")
    parser.add_argument("--report", required=True, type=Path)
    args = parser.parse_args()
    parent = Path(__file__).resolve().parents[2] / ".local" / "qualification"
    parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="rl-monitor-overlap-", dir=parent) as directory:
        result = verify(Path(directory), (args.saved_by or args.bin).resolve(), args.bin.resolve())
    args.report.parent.mkdir(parents=True, exist_ok=True)
    args.report.write_text(json.dumps(result, indent=2) + "\n", encoding="utf8")
    print("PASS the offline window reopened centered on the monitor that owned most of its saved bounds")

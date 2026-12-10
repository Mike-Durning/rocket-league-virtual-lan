"""Measure native navigation to rendered pixels, idle and under the browser qualification workload."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
from pathlib import Path
import platform
import subprocess
import tempfile
import time

from browser_load import exercise
from engine_load import timings
from native_frame import ClientFrame
from native_navigation import calibrate, navigate, navigation_controls, result
from native_window import NativeWindow, PhysicalPixels
from on_demand_contract import wait_for
from paired_host import PairedHost
from private_desktop import PrivateDesktop


def machine():
    query = ("@{os=(Get-CimInstance Win32_OperatingSystem).Caption;"
             "cpu=@((Get-CimInstance Win32_Processor).Name);"
             "gpu=@((Get-CimInstance Win32_VideoController).Name)} | ConvertTo-Json -Compress")
    result = subprocess.run(["powershell.exe", "-NoProfile", "-NonInteractive", "-Command", query],
                            capture_output=True, check=True, timeout=30, text=True,
                            creationflags=subprocess.CREATE_NO_WINDOW)
    return dict(json.loads(result.stdout), os_version=platform.version())


def summarize(samples):
    if not samples:
        return {"input_to_pixels": {"samples": 0}, "paired_status": {"samples": 0}}
    return {"input_to_pixels": timings([s["action_to_pixels_ms"] for s in samples]),
            "paired_status": timings([s[phase]["ms"] for s in samples for phase in ("before", "after")])}


def measure(controls, frame, directory, binaries, host, engine, input_kind, seconds):
    def status():
        start = time.perf_counter_ns()
        payload = host.submit("status")["Ok"]
        elapsed = (time.perf_counter_ns() - start) / 1_000_000
        assert payload["running"] and payload["pid"] == engine["pid"], payload
        return {"free_import_slots": payload["available_import_slots"], "ms": round(elapsed, 3)}

    play = calibrate(controls, frame, "play")
    maps = calibrate(controls, frame, "maps")
    source, destination = maps, play
    if input_kind == "keyboard":
        controls.write(b"focus maps\n")
        assert result(controls)["focus"], "Initial Maps tab did not receive keyboard focus"

    def switch_page():
        nonlocal source, destination
        sample = navigate(controls, frame, source, destination, status, input_kind)
        source, destination = destination, source
        return sample

    def slots(sample, count):
        return all(sample[phase]["free_import_slots"] == count for phase in ("before", "after"))

    for _ in range(2):
        switch_page()
    idle = []
    for _ in range(25):
        idle.append(switch_page())
        time.sleep(.12)
    capacity = engine["available_import_slots"]
    assert capacity > 0 and all(slots(sample, capacity) for sample in idle)
    print("Idle navigation:", summarize(idle), flush=True)

    loaded, full = [], []
    with ThreadPoolExecutor(max_workers=1) as pool:
        loader = pool.submit(exercise, binaries, directory, seconds)
        wait_for(lambda: status()["free_import_slots"] == 0 or loader.done(), seconds=40)
        start = time.monotonic()
        while not loader.done() and time.monotonic() - start < seconds:
            sample = switch_page()
            loaded.append(sample)
            if slots(sample, 0):
                full.append(sample)
            if len(full) >= 32 and time.monotonic() - start >= 15:
                break
            time.sleep(.15)
        workload = loader.result(timeout=seconds + 140)
    assert workload["engine_pid"] == engine["pid"]
    return {"client": frame.window.geometry(), "headings": [p.evidence() for p in (play, maps)],
            "engine_pid": engine["pid"], "workload": workload, "target_ms": 100,
            "input": input_kind, "method": (
                "QPC from WM_KEYDOWN Return on the focused tab to exact destination pixels returned by PrintWindow"
                if input_kind == "keyboard" else
                "QPC from the native UI Automation Toggle call to exact destination pixels returned by PrintWindow"),
            "idle": summarize(idle), "queue_full": summarize(full),
            "idle_transitions": idle, "loaded_transitions": loaded}


def verify(binaries, assets, directory, input_kind, seconds):
    profile, marker = directory / "profile", directory / "connected"
    exe = binaries / "rl-desktop.exe"
    host = PairedHost(binaries, profile, assets, directory)
    try:
        host.start()
        assert host.submit("status")["Ok"] == {"running": False}
        with PrivateDesktop() as desktop, PhysicalPixels():
            desktop.launch_shell([exe, "--profile", profile, "--health-file", marker])
            try:
                wait_for(marker.exists, seconds=40)
                window = NativeWindow(wait_for(lambda: desktop.visible_window("RL LAN Companion — profile")))
                engine = host.submit("status")["Ok"]
                with ClientFrame(window) as frame, navigation_controls(desktop, window) as controls:
                    report = measure(controls, frame, directory, binaries, host, engine, input_kind, seconds)
            finally:
                desktop.run_command([exe, "--profile", profile, "--exit-shell"])
                assert desktop.wait_shell(15000)
    finally:
        try:
            if host.cookie and host.submit("status")["Ok"].get("running"):
                host.submit("shutdown")
                wait_for(lambda: not host.submit("status")["Ok"]["running"])
        finally:
            host.close()
    hashes = {}
    for name in ("rl-desktop", "rl-engine", "rl-cli", "rl-preview"):
        with (binaries / f"{name}.exe").open("rb") as artifact:
            hashes[name] = hashlib.file_digest(artifact, "sha256").hexdigest()
    return dict(report, machine=machine(), binary_directory=str(binaries), binaries_sha256=hashes)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin", required=True, type=Path)
    parser.add_argument("--assets", required=True, type=Path)
    parser.add_argument("--report", required=True, type=Path)
    parser.add_argument("--input", choices=("keyboard", "accessibility"), default="keyboard")
    parser.add_argument("--seconds", type=int, default=55, help="Duration of real MCP import submissions")
    args = parser.parse_args()
    if args.seconds <= 0:
        parser.error("--seconds must be positive")
    with tempfile.TemporaryDirectory(prefix="rl-native-input-") as folder:
        evidence = verify(args.bin.resolve(), args.assets.resolve(), Path(folder), args.input, args.seconds)
    args.report.parent.mkdir(parents=True, exist_ok=True)
    args.report.write_text(json.dumps(evidence, indent=2) + "\n", encoding="utf8")
    print(json.dumps({key: evidence[key] for key in ("idle", "queue_full")}, indent=2))
    assert evidence["queue_full"]["input_to_pixels"]["samples"] >= 25, "Too few queue-full transitions"
    for phase in ("idle", "queue_full"):
        for metric in ("input_to_pixels", "paired_status"):
            observed = evidence[phase][metric]["p95_ms"]
            assert observed < evidence["target_ms"], f"{phase} {metric} p95 was {observed} ms (target <100 ms)"

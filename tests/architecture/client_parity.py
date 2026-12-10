"""Compare application results across three clients attached to the same engine."""
import json
import subprocess
import time

from profile_contract import MODERN


def clients(command, browser):
    def cli(name, args):
        response = subprocess.run([*command, name, json.dumps(args)], text=True,
                                  capture_output=True, timeout=12)
        assert response.returncode in (0, 1) and response.stdout.strip(), response
        return json.loads(response.stdout)

    def mcp(name, args):
        call = {"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                "params": {"_meta": MODERN, "name": name, "arguments": args}}
        reply = subprocess.run([*command, "mcp"], input=json.dumps(call) + "\n", text=True,
                               capture_output=True, check=True, timeout=12)
        return json.loads(reply.stdout)["result"]["structuredContent"]

    def paired(name, args):
        response = browser(name, args)
        return {"error": response["Err"]} if "Err" in response else response["Ok"]

    return {"cli": cli, "mcp": mcp, "paired": paired}


def verify_stopped_access(interfaces, directory):
    for name, invoke in interfaces.items():
        output = directory / f"stopped-{name}.json"
        requests = (("snapshot", {}), ("get_settings", {}), ("list_jobs", {}),
                    ("get_job", {"id": "missing"}), ("inspect_draft", {"id": "missing"}),
                    ("diagnose_network", {}), ("export_diagnostics", {"path": str(output)}),
                    ("stop_for_update", {}), ("shutdown", {}))
        for operation, args in requests:
            response = invoke(operation, args)
            assert response.get("error", {}).get("code") == "stopped", (name, operation, response)
            assert invoke("status", {}) == {"running": False}, (name, operation)
        assert not output.exists()
    print("PASS status and nine passive operations per interface kept the profile stopped across CLI, MCP and paired HTTP")


def verify_diagnostic_exports(interfaces, directory):
    pid = interfaces["cli"]("status", {})["pid"]
    for name, invoke in interfaces.items():
        path = directory / f"running-{name}.json"
        receipt = invoke("export_diagnostics", {"path": str(path)})
        deadline = time.monotonic() + 10
        while True:
            job = invoke("get_job", {"id": receipt["job_id"]})
            if job["state"] == "succeeded":
                break
            assert job["state"] in ("queued", "running") and time.monotonic() < deadline, job
            time.sleep(.04)
        report = json.loads(path.read_bytes())
        assert {"app_version", "protocol", "network_ready", "map_ready"}.issubset(report)
        assert invoke("status", {})["pid"] == pid
    print(f"PASS all three clients exported a diagnostic report from the same explicitly started engine PID {pid}")


def compare_interfaces(interfaces, published_job):
    settings = interfaces["cli"]("get_settings", {})
    for operation, args in (("get_settings", {}), ("get_job", {"id": published_job}),
                            ("get_job", {"id": "missing-job"})):
        results = [invoke(operation, args) for invoke in interfaces.values()]
        assert results[0] == results[1] == results[2], (operation, results)
        if args.get("id") == "missing-job":
            assert results[0]["error"]["code"] == "not_found"

    for invoke in interfaces.values():
        placement = invoke("set_placement", {"revision": settings["frontend_revision"], "window": None})
        assert placement["error"]["code"] == "forbidden" and not placement["error"]["retryable"], placement
        invalid = invoke("set_appearance", {"revision": settings["frontend_revision"],
                                            "theme": "system", "navigation": ["maps", "maps"]})
        deadline = time.monotonic() + 10
        while True:
            job = invoke("get_job", {"id": invalid["job_id"]})
            if job["state"] == "failed":
                break
            assert job["state"] in ("queued", "running") and time.monotonic() < deadline, job
            time.sleep(.04)
        assert job["error"]["code"] == "invalid" and not job["error"]["retryable"], job
        assert invoke("get_settings", {}) == settings

"""Exercise the real executable boundary using disposable profiles and local files."""
import argparse
import concurrent.futures
import json
import pathlib
import subprocess
import tempfile
import time
import uuid

MODERN = {"io.modelcontextprotocol/protocolVersion": "2026-07-28",
          "io.modelcontextprotocol/clientCapabilities": {}}


def running_image(pid):
    query = ("[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)\n"
             f"(Get-Process -Id {int(pid)} -ErrorAction Stop).Path")
    path = subprocess.check_output(["powershell.exe", "-NoProfile", "-NonInteractive",
                                    "-Command", query], encoding="utf8", timeout=12)
    return pathlib.Path(path.strip()).resolve(strict=True)


def verify(binaries, folder):
    executable = str(binaries / "rl-cli.exe")
    profile = folder / "profile"
    command = [executable, "--profile", str(profile)]

    def cli(operation, args=None, token=None, success=True):
        flags = ["--request-id", token] if token else []
        run = subprocess.run(command + flags + [operation, json.dumps(args or {})],
                             capture_output=True, timeout=25, encoding="utf8")
        assert (run.returncode == 0) == success, (operation, run.stdout, run.stderr)
        return json.loads(run.stdout)

    def mcp(name, args):
        request = {"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                   "params": {"_meta": MODERN, "name": name, "arguments": args}}
        run = subprocess.run(command + ["mcp"], input=json.dumps(request) + "\n",
                             capture_output=True, timeout=25, encoding="utf8", check=True)
        response = json.loads(run.stdout)["result"]
        assert response["resultType"] == "complete", response
        return response["structuredContent"]

    def result(receipt, caller=cli, state="succeeded"):
        for _ in range(150):
            job = caller("get_job", {"id": receipt["job_id"]})
            if job["state"] not in ["queued", "running"]:
                assert job["state"] == state, job
                return job.get("result") if state == "succeeded" else job["error"]
            time.sleep(0.05)
        raise AssertionError("Accepted job did not terminate")

    def stopped():
        for _ in range(100):
            if cli("status") == {"running": False}:
                return
            time.sleep(0.05)
        raise AssertionError("Engine did not stop")

    source = folder / "rings.udk"
    source.write_bytes(b"reviewed fixture" * 8192)
    try:
        assert cli("status") == {"running": False}
        assert mcp("get_job", {"id": "unknown"})["error"]["code"] == "stopped"
        diagnostic = folder / "diagnostic.json"
        export_args = {"path": str(diagnostic)}
        cli_error = cli("export_diagnostics", export_args, success=False)["error"]["code"]
        mcp_error = mcp("export_diagnostics", export_args)["error"]["code"]
        assert cli_error == mcp_error == "stopped" and not diagnostic.exists()
        assert cli("status") == {"running": False}
        assert not profile.exists()
        with concurrent.futures.ThreadPoolExecutor(max_workers=4) as pool:
            starts = list(pool.map(lambda i: (cli if i % 2 else mcp)("start", {}), range(4)))
        assert len({s["pid"] for s in starts}) == 1, starts
        pid = starts[0]["pid"]
        image = running_image(pid)
        assert image.samefile(binaries / "rl-engine.exe"), image
        export = mcp("export_diagnostics", export_args)
        result(export, cli)
        report = json.loads(diagnostic.read_bytes())
        assert {"app_version", "protocol", "network_ready", "map_ready"}.issubset(report)
        assert cli("status")["pid"] == pid
        legacy = [{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"fixture","version":"1"}}},
                  {"jsonrpc":"2.0","method":"notifications/initialized"},
                  {"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}},
                  {"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"status","arguments":{}}}]
        transcript=subprocess.run(command+["mcp"],input="".join(json.dumps(msg)+"\n" for msg in legacy),text=True,capture_output=True,check=True,timeout=12)
        calls={msg["id"]:msg["result"] for msg in map(json.loads,transcript.stdout.splitlines())}
        assert calls[1]["protocolVersion"]=="2025-06-18"
        assert calls[3]["structuredContent"]["pid"]==starts[0]["pid"]
        listed=json.loads(subprocess.check_output(command+["list"]))
        discovery = {"jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": {"_meta": MODERN}}
        fresh = subprocess.run(command + ["mcp"], input=json.dumps(discovery) + "\n", capture_output=True,
                               encoding="utf8", check=True, timeout=12)
        stateless = json.loads(fresh.stdout)["result"]
        assert stateless["resultType"] == "complete"
        catalogs = [calls[2]["tools"], stateless["tools"]]
        descriptions = {name: json.loads(subprocess.check_output(command + ["describe", name], timeout=12))
                        for name in listed}
        for tools in catalogs:
            assert len(tools) == len(descriptions) == len(listed) and {t["name"] for t in tools} == set(listed)
            for tool in tools:
                described = descriptions[tool["name"]]
                assert all(described[k] == tool[k] for k in ("name", "description", "inputSchema")), tool["name"]
                assert described["inputSchema"]["type"] == "object" and described["description"]
        empty = sum(not spec["inputSchema"]["properties"] for spec in descriptions.values())
        print(f"PASS CLI describe and both MCP discovery modes agree on all {len(listed)} operations, including {empty} with no arguments")

        receipt = mcp("stage_import", {"path": str(source)})
        # The submitting MCP process has exited. This call opens a new adapter.
        staged = result(receipt, mcp)
        assert cli("snapshot")["maps"] == []
        draft = cli("inspect_draft", {"id": staged["draft_id"]})
        source.write_bytes(b"later external edit")
        changed = result(cli("edit_import", {"id": draft["id"], "revision": 1,
                             "main_file": "rings.udk", "name": "Reviewed Rings", "author": "Test"}))
        assert changed["revision"] == 2
        stale = result(cli("apply_import", {"id": draft["id"], "revision": 1}), state="failed")
        shared = cli("snapshot")
        assert stale["code"] == "conflict" and shared["maps"] == []
        assert shared.get("error") is None, shared.get("error")
        args = {"id": draft["id"], "revision": 2}
        token = str(uuid.uuid4())
        apply = cli("apply_import", args, token)
        assert cli("apply_import", args, token)["job_id"] == apply["job_id"]
        map_id = result(apply, mcp)["map_id"]
        assert result(mcp("apply_import", args))["map_id"] == map_id
        assert cli("snapshot")["maps"][0]["name"] == "Reviewed Rings"
        assert (profile / "cache" / "maps" / map_id / "files/rings.udk").read_bytes() == b"reviewed fixture" * 8192
        assert cli("set_placement", {"revision": "x", "window": None}, success=False)["error"]["code"] == "forbidden"

        current = cli("get_settings")
        a = dict(revision=current["frontend_revision"], theme="dark", navigation=current["frontend"]["navigation"])
        b = dict(a, theme="light")
        with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:
            edits = list(pool.map(lambda args: cli("set_appearance", args), (a, b)))
        until = time.monotonic() + 8
        while True:
            outcomes = [cli("get_job", {"id": e["job_id"]}) for e in edits]
            if all(j["state"] in ("succeeded", "failed") for j in outcomes): break
            assert time.monotonic() < until
        assert sorted(j["state"] for j in outcomes) == ["failed", "succeeded"], outcomes
        assert next(j for j in outcomes if j["state"] == "failed")["error"]["code"] == "conflict"

        config = profile / "frontend.json"
        good = json.loads(config.read_text())
        def await_settings(predicate):
            end = time.monotonic() + 6
            while time.monotonic() < end:
                view = cli("get_settings")
                if predicate(view): return view
                time.sleep(0.04)
            raise AssertionError(view)
        config.write_text("{broken")
        assert await_settings(lambda s: s["frontend_error"])["frontend"] == good
        config.unlink()
        await_settings(lambda s: s["frontend_error"])
        good["theme"] = "system"
        config.write_text(json.dumps(good))
        await_settings(lambda s: s["frontend"] == good and not s["frontend_error"])
        cli("shutdown")
        stopped()
        assert cli("start")["pid"] != starts[0]["pid"]
        assert cli("get_job", {"id": apply["job_id"]})["result"]["map_id"] == map_id
        assert cli("inspect_draft", {"id": draft["id"]})["applied"]
        print("PASS: profile startup race, passive lookup, stateless MCP, durable jobs, exact draft/apply, guarded config, native placement authorization and restart")
        return {"engine_image": str(image), "engine_pid": pid, "operations_per_catalog": len(listed),
                "stopped_export": {"cli": cli_error, "mcp": mcp_error},
                "mcp_export_verified_by_cli": export["job_id"], "diagnostic_version": report["app_version"],
                "applied_map_id_after_restart": map_id}
    finally:
        if cli("status").get("running"):
            cli("shutdown")
            stopped()


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--bin", type=pathlib.Path, required=True)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="rl-adr-contract-") as directory:
        verify(args.bin.resolve(), pathlib.Path(directory))

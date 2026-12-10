"""Compare invalid application inputs through each public adapter on a stopped profile."""
import json
import subprocess
import uuid

from engine_load import request as tool_request


def verify_arguments(command, request):
    cases = [("get_job", {}, "id"), ("inspect_draft", {"id": 12}, "string"),
             ("ready", {"ready": "yes"}, "boolean"), ("status", {"unexpected": True}, "unexpected")]
    failures = []
    for index, (name, args, expected) in enumerate(cases):
        direct = subprocess.run([*command, name, json.dumps(args)], capture_output=True,
                                encoding="utf8", timeout=12)
        native_error = json.loads(direct.stdout or "{}").get("error", {})

        rpc = tool_request(index, name, args)
        adapter = subprocess.run([*command, "mcp"], input=json.dumps(rpc) + "\n",
                                 capture_output=True, check=True, encoding="utf8", timeout=12)
        rpc_error = json.loads(adapter.stdout).get("error", {})
        tool_error = {**rpc_error.get("data", {}), "message": rpc_error.get("message", "")}

        status, _, body = request("POST", "/api/call", {"version": 2, "request_id": str(uuid.uuid4()),
                                                       "command": {"operation": name, **args}})
        try:
            http_error = json.loads(body).get("Err", {})
        except ValueError:
            http_error = {"message": body.decode("utf8")}

        for interface, error, transport_ok in (("CLI", native_error, direct.returncode == 1),
                                               ("MCP", tool_error, rpc_error.get("code") == -32602),
                                               ("paired HTTP", http_error, status == 422)):
            if (not transport_ok or error.get("code") != "invalid" or error.get("retryable") is not False
                    or expected not in error.get("message", "")):
                failures.append((name, interface, error.get("code"), error.get("message", direct.stderr)[:100]))
        message = native_error.get("message")
        if message and (message != tool_error["message"] or message not in http_error.get("message", "")):
            failures.append((name, "different argument diagnostics", message))
    assert not failures, failures

    invalid_json = b'{"id":'
    direct = subprocess.run([*command, "get_job", "-"], input=invalid_json, capture_output=True, timeout=12)
    assert direct.returncode == 1 and json.loads(direct.stdout)["error"]["code"] == "invalid"
    status, _, body = request("POST", "/api/call", invalid_json)
    assert status == 400 and json.loads(body)["Err"]["code"] == "invalid"
    assert request("POST", "/api/call", {}, {"Content-Type": "text/plain"})[0] == 415

    stopped = subprocess.run([*command, "status"], capture_output=True, encoding="utf8", check=True, timeout=12)
    assert json.loads(stopped.stdout) == {"running": False}
    print(f"PASS {len(cases)} invalid inputs returned CLI exit 1, MCP -32602 and HTTP 422 with matching diagnostics and non-retryable invalid codes")
    print("PASS malformed JSON produced an input error, unsupported HTTP media type returned 415 and the engine stayed stopped")

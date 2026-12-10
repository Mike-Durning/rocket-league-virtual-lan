"""Pair a disposable test profile with its real local HTTP host."""
import http.client
import json
import os
import socket
import subprocess
import time
from urllib.parse import parse_qs, urlsplit
import uuid


class PairedHost:
    def __init__(self, binaries, profile, assets, directory):
        self.descriptor = directory / "review.json"
        executable = "rl-preview.exe" if os.name == "nt" else "rl-preview"
        self.command = [binaries / executable, "--profile", profile, "--assets", assets,
                        "--session-file", self.descriptor]
        self.process = None
        self.cookie = ""

    def start(self, *, env=None, cwd=None):
        self.process = subprocess.Popen(self.command, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                                        env=env, cwd=cwd)
        for _ in range(120):
            if self.descriptor.exists() and self.descriptor.stat().st_size:
                break
            assert self.process.poll() is None, "Fixture host exited before pairing"
            time.sleep(.05)
        launch = json.loads(self.descriptor.read_text(encoding="utf8"))
        url = urlsplit(launch["url"])
        self.hostname, self.port, self.origin = url.hostname, url.port, launch["origin"]
        assert self.request("GET", "/api/status")[0] == 401
        token = parse_qs(url.fragment)["pair"][0]
        assert self.request("POST", "/api/pair", {"token": token}, {"Origin": "http://127.0.0.1:1"})[0] == 403
        code, session, _ = self.request("POST", "/api/pair", {"token": token})
        assert code == 204 and "HttpOnly" in session and "SameSite=Strict" in session
        self.cookie = session.split(";")[0]

    def open_request(self, method, path, body=None, headers=None, *, receive_buffer=None):
        connection = http.client.HTTPConnection(self.hostname, self.port, timeout=8)
        payload = body if body is None or isinstance(body, bytes) else json.dumps(body)
        try:
            if receive_buffer is not None:
                connection.connect()
                connection.sock.setsockopt(socket.SOL_SOCKET, socket.SO_RCVBUF, receive_buffer)
            connection.request(method, path, body=payload, headers={"Origin": self.origin,
                               "Content-Type": "application/json", "Cookie": self.cookie, **(headers or {})})
            return connection, connection.getresponse()
        except BaseException:
            connection.close()
            raise

    def request(self, method, path, body=None, headers=None):
        connection, response = self.open_request(method, path, body, headers)
        try:
            return response.status, response.getheader("Set-Cookie"), response.read()
        finally:
            response.close()
            connection.close()

    def submit(self, op, args=None):
        status, _, payload = self.request("POST", "/api/call", {"version": 2, "request_id": str(uuid.uuid4()),
                                         "command": {"operation": op, **(args or {})}})
        assert status == 200, payload
        return json.loads(payload)

    def close(self):
        if self.process is not None:
            self.process.terminate()
            self.process.wait(timeout=10)


class EventReader:
    def __init__(self, host, stack, receive_buffer=None):
        connection, self.response = host.open_request("GET", "/api/events", receive_buffer=receive_buffer)
        stack.callback(connection.close)
        stack.callback(self.response.close)
        assert self.response.status == 200, self.response.status
        self.receive_buffer = connection.sock.getsockopt(socket.SOL_SOCKET, socket.SO_RCVBUF)
        self.revisions = []
        self.byte_count = 0
        self.view = None

    def read(self):
        line = self.response.readline()
        assert line, "Reader lost its stream"
        self.byte_count += len(line)
        event = json.loads(line)
        previous = self.view
        self.view = event.get("view")
        if event["kind"] == "snapshot":
            revision = self.view["revision"]
            assert previous is None or revision >= previous["revision"], revision
            self.revisions.append(revision)
        return event["kind"]

    def through(self, revision):
        while self.view is None or self.view["revision"] < revision:
            assert self.read() == "snapshot"
        return self.view

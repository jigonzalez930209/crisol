"""The shipped servers, driven as separate processes over their real protocols."""

from __future__ import annotations

import json
import os
import socket
import subprocess
import time

import pytest
from websockets.sync.client import connect

from x11 import TARGET


def spec() -> dict:
    button = {"kind": "button", "id": "wipe", "label": "Wipe", "variant": "danger", "enabled": True}
    return {
        "version": 1,
        "commands": [{"id": "wipe", "title": "Wipe"}, {"id": "hello", "title": "Hello"}],
        "widgets": [button],
    }


@pytest.fixture
def spec_file(tmp_path):
    path = tmp_path / "app.json"
    path.write_text(json.dumps(spec()))
    return path


class Mcp:
    def __init__(self, spec_file) -> None:
        self.program = subprocess.Popen(
            [str(TARGET / "crisol-mcp"), "--spec", str(spec_file), "--read-write"],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            text=True,
            env={**os.environ, "CRISOL_CONFIRM": "sesame"},
        )
        self.ids = 0

    def request(self, method: str, **params) -> dict:
        self.ids += 1
        message = {"jsonrpc": "2.0", "id": self.ids, "method": method, "params": params}
        self.program.stdin.write(json.dumps(message) + "\n")
        self.program.stdin.flush()
        return json.loads(self.program.stdout.readline())

    def tool(self, name: str, **arguments) -> tuple[bool, str]:
        result = self.request("tools/call", name=name, arguments=arguments)["result"]
        return not result["isError"], result["content"][0]["text"]


@pytest.fixture
def mcp(spec_file):
    server = Mcp(spec_file)
    yield server
    server.program.stdin.close()
    server.program.wait(10)


def test_ping_is_answered(mcp):
    assert mcp.request("ping")["result"] == {}


def test_a_danger_button_asks_for_confirmation(mcp):
    ok, message = mcp.tool("run_command", id="wipe")
    assert not ok and "confirm" in message.lower(), message
    ok, message = mcp.tool("run_command", id="wipe", confirmation="sesame")
    assert ok, message


def test_a_command_without_an_enabled_field_runs(mcp):
    ok, message = mcp.tool("run_command", id="hello")
    assert ok, message


@pytest.mark.parametrize(
    "patch",
    [
        {"op": "replace", "path": "/widgets/0", "value": {"kind": "button", "id": "wipe", "label": "Wipe", "variant": "primary", "enabled": True}},
        {"op": "replace", "path": "/widgets", "value": []},
        {"op": "replace", "path": "/widgets/0/variant", "value": "primary"},
    ],
)
def test_a_patch_cannot_disarm_a_destructive_button(mcp, patch):
    before = mcp.tool("get_spec")[1]
    ok, message = mcp.tool("apply_patch", patch=patch)
    assert not ok, message
    assert mcp.tool("get_spec")[1] == before


def test_an_idle_remote_client_stays_connected(spec_file):
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        port = probe.getsockname()[1]
    server = subprocess.Popen(
        [str(TARGET / "crisol-remote"), "--spec", str(spec_file), "--addr", f"127.0.0.1:{port}"]
    )
    try:
        for _ in range(100):
            try:
                client = connect(f"ws://127.0.0.1:{port}", ping_interval=None)
                break
            except OSError:
                time.sleep(0.1)
        with client:
            client.recv(timeout=5)  # hello
            client.recv(timeout=5)  # spec
            # Past the 60 s idle limit; the client only answers the server's pings.
            deadline = time.monotonic() + 75
            while time.monotonic() < deadline:
                try:
                    client.recv(timeout=max(0.1, deadline - time.monotonic()))
                except TimeoutError:
                    pass
            assert client.ping().wait(5), "the server dropped an idle client"
    finally:
        server.terminate()
        server.wait(10)

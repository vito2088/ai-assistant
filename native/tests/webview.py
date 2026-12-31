"""Windows integration test. Uses only a loopback web fixture and a fake model."""
import ctypes
from ctypes import wintypes
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import subprocess
import sys
import threading
import time

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))
from assistant import Assistant


class Fixture(BaseHTTPRequestHandler):
    def do_GET(self):
        body = """<!doctype html><meta charset=utf-8><title>Native Demo</title>
<style>body{font:16px system-ui;margin:36px;color:#254573}a{color:#455acf}</style>
<h1>Browser demo</h1><p>Temporary local fixture</p>
<input type=password value="secret-demo"><textarea>private-note</textarea>
<p><a href="/next">Next page</a></p>"""
        if self.path == "/next":
            body = "<title>Next page</title><h1>Navigation confirmed</h1>"
        if self.path == "/popup":
            body = """<title>Popup demo</title>
            <style>body {background:#e9f1f3; color:#254573; margin:24px}</style>
            <h2>Local page</h2><p>Viewport position check</p>
            <script>setTimeout(() => window.open('/next', '_blank'), 150)</script>"""
        self.send_response(200)
        self.send_header("Content-Type", "text/html")
        self.end_headers()
        self.wfile.write(body.encode())

    def do_POST(self):
        body = self.rfile.read(int(self.headers["Content-Length"]))
        if (self.path != "/v1/chat/completions" or b"secret-demo" in body
                or b"private-note" in body or b"Browser demo" not in body):
            self.send_error(400)
            return
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.end_headers()
        answer = json.dumps({"action": "open", "index": 1})
        self.wfile.write(json.dumps({"choices": [{"message": {"content": answer}}]}).encode())


def wait_for(query, timeout=15):
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        if result := query():
            return result
        time.sleep(0.15)
    raise TimeoutError("WebView2 did not become ready")


def submit_address(app, url):
    """Exercise the focused input and its blink timer on first WebView creation."""
    app.browser("address_suggestions", open=True)
    # Wait for the focused input to render before posting native character events.
    app.call("screenshot")
    user = ctypes.windll.user32
    windows = []

    @ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    def collect(hwnd, _):
        pid = wintypes.DWORD()
        user.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
        if pid.value == app.process.pid and user.IsWindowVisible(hwnd):
            windows.append(hwnd)
        return True

    user.EnumWindows(collect, 0)
    hwnd, = windows
    for char in url:
        user.PostMessageW(hwnd, 0x102, ord(char), 1)  # WM_CHAR
    time.sleep(0.4)
    user.PostMessageW(hwnd, 0x100, 13, 0x001C0001)  # Enter down
    user.PostMessageW(hwnd, 0x101, 13, 0xC01C0001)  # Enter up


def scripted_browser():
    with Assistant() as app:
        app.call("navigate", page="browser")
        submit_address(app, "http://127.0.0.1:18827/")
        def loaded():
            tab = app.browser("tabs")["tabs"][0]
            return not tab["loading"] and tab["title"] == "Native Demo"

        wait_for(loaded)
        app.browser("toggle_bookmark")
        bookmark, = app.browser("bookmarks")
        history = app.browser("history_state")
        assert history["total"] == 1 and "127.0.0.1" not in str(history)
        def reject_range(value):
            try:
                app.browser("filter_history", range=value)
            except RuntimeError:
                return
            raise AssertionError("Unexpected history filter success")

        reject_range("today")
        app.browser("history")
        assert app.browser("history_state")["range"] == "all"
        for value in ("today", "last_7_days", "last_30_days"):
            app.browser("filter_history", range=value)
            state = app.browser("history_state")
            assert state["range"] == value and state["matched"] == state["total"] == 1
            assert "127.0.0.1" not in str(state) and "Native Demo" not in str(state)
        reject_range("unlimited")
        assert app.browser("history_state") == state
        print("history", app.call("screenshot"), flush=True)
        try:
            app.browser("address_suggestions", open=True)
        except RuntimeError:
            pass
        else:
            raise AssertionError("Address suggestions opened over history")
        app.browser("prompt_clear_history")
        assert app.browser("history_state")["confirming"]
        reject_range("all")
        app.browser("history")
        app.browser("history")
        assert app.browser("history_state")["range"] == "all"
        app.browser("history")
        assert app.browser("history_state")["total"] == 1
        app.browser("create_bookmark_folder", name="资料")
        app.browser("rename_bookmark", url=bookmark["url"], title="演示")
        app.browser("bookmark_position", sidebar=True)
        prefs = app.browser("preferences")
        assert prefs["sidebar_bookmarks"] and "资料" in prefs["folders"]
        assert app.browser("bookmarks")[0]["label"] == "演示"
        app.browser("bookmark_position", sidebar=False)
        app.browser("zoom",percent=120)
        assert app.browser("preferences")["zoom"]==120
        try:
            app.browser("zoom",percent=250)
            raise AssertionError("invalid zoom")
        except RuntimeError:
            pass
        app.browser("zoom",percent=100)
        app.browser("move_bookmark",url=bookmark["url"],folder="项目")
        assert app.browser("bookmarks")[0]["folder"]=="项目"
        try:
            app.browser("move_bookmark",url=bookmark["url"],folder="x"*33)
        except RuntimeError:
            pass
        else:
            raise AssertionError("Overlong folder name")
        app.browser("move_bookmark",url=bookmark["url"],folder="")
        rev = app.browser("read")["revision"]
        wait_for(lambda: app.browser("snapshot", revision=rev)["ready"])
        clip = app.browser("clip_note", revision=rev)
        assert clip == {"saved": True, "truncated": False}
        note, = app.call("list_notes")
        assert "Browser demo" in note["text"] and "http://127.0.0.1:18827/" in note["text"]
        assert "private-note" not in note["text"] and "secret-demo" not in note["text"]
        result = app.browser("propose_link", revision=rev, index=1)
        assert result["pending_confirmation"]
        assert app.browser("tabs")["tabs"][0]["url"].endswith("18827/")
        shot = app.call("screenshot")
        assert Path(shot["path"]).read_bytes().startswith(b"\x89PNG")
        print(shot, flush=True)
        app.browser("new_tab")
        try:
            app.browser("clip_note", revision=rev)
        except RuntimeError:
            assert len(app.call("list_notes")) == 1
        else:
            raise AssertionError("Saved an outdated snapshot")
        try:
            app.browser("snapshot", revision=rev)
        except RuntimeError:
            pass
        else:
            raise AssertionError("Old snapshot survived a tab change")
        app.browser("open", address="http://127.0.0.1:18827/popup")
        def opened():
            state = app.browser("tabs")
            return len(state["tabs"]) == 3 and any(
                t["id"] == state["active"] and t["url"].endswith("/next")
                and t["title"] == "Next page" and not t["loading"]
                for t in state["tabs"]
            )

        wait_for(opened)
        before = app.browser("tabs")
        app.browser("address_suggestions", open=True)
        assert app.browser("tabs")["suggesting"]
        print("suggestions", app.call("screenshot"), flush=True)
        app.browser("address_suggestions", open=False)
        assert app.browser("tabs") == before
        print("restored", app.call("screenshot"), flush=True)


if __name__ == "__main__":
    os.chdir(ROOT)
    os.environ.update(ASSISTANT_AI_BASE_URL="http://127.0.0.1:18827/v1",
                      ASSISTANT_AI_MODEL="test", ASSISTANT_AI_KEY="")
    os.environ.setdefault("CARGO_TARGET_DIR", str(
        Path(os.environ["LOCALAPPDATA"]) / "my-assistant-native" / "target"))
    with ThreadingHTTPServer(("127.0.0.1", 18827), Fixture) as server:
        threading.Thread(target=server.serve_forever, daemon=True).start()
        try:
            scripted_browser()
            subprocess.run(["cargo", "test", "--locked", "real_webview", "--",
                            "--ignored", "--nocapture"], check=True, timeout=600)
        finally:
            server.shutdown()

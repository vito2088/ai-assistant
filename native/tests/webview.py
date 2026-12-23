"""Windows integration test. Uses only a loopback web fixture and a fake model."""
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


def scripted_browser():
    with Assistant() as app:
        app.call("navigate", page="browser")
        app.browser("open", address="http://127.0.0.1:18827/")
        def loaded():
            tab = app.browser("tabs")["tabs"][0]
            return not tab["loading"] and tab["title"] == "Native Demo"

        wait_for(loaded)
        app.browser("toggle_bookmark")
        assert len(app.browser("bookmarks")) == 1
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

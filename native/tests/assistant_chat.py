"""Exercise the shared AI / pet contract without external model requests."""
import json
import os
import sys
import time
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from assistant import Assistant

seen = []
class Model(BaseHTTPRequestHandler):
    def do_POST(self):
        assert self.path == "/v1/chat/completions"
        request = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        assert request["model"] == "test-local" and request["stream"]
        history = request["messages"]
        seen.append(history)
        text = history[-1]["content"]
        if text == "失败":
            self.send_error(503)
            return
        self.send_response(200)
        self.send_header("Content-Type", "application/json" if text == "继续" else "text/event-stream")
        self.end_headers()
        if text == "继续":
            self.wfile.write(json.dumps({"choices":[{"message":{"content":"记得，早班九点开始。"}}]}).encode())
            return
        for chunk in ["早班", "九点开始。"]:
            packet = json.dumps({"choices":[{"delta":{"content":chunk}}]})
            self.wfile.write(("data: " + packet + "\n\n").encode())
            self.wfile.flush()
            if text == "停止":
                time.sleep(0.5)
                return
        self.wfile.write(b"data: [DONE]\n\n")


def rejected(app, op, **params):
    try:
        app.call(op, **params)
    except RuntimeError:
        return
    raise AssertionError(op)


def wait_done(app):
    for _ in range(100):
        state = app.call("assistant_state")
        if not state["running"]:
            return state
        time.sleep(.05)
    raise AssertionError("model timeout")


with ThreadingHTTPServer(("127.0.0.1", 0), Model) as server:
    threading.Thread(target=server.serve_forever, daemon=True).start()
    os.environ.update(ASSISTANT_AI_BASE_URL=f"http://127.0.0.1:{server.server_port}/v1",
                      ASSISTANT_AI_KEY="mock-secret", ASSISTANT_AI_MODEL="test-local")
    with Assistant() as app:
        app.call("navigate", page="assistant")
        assert "codex" not in str(app.call("navigation")).lower()
        rejected(app,"navigate",page="codex")
        state = app.call("assistant_state")
        assert "mock-secret" not in str(state) and "127.0.0.1" not in str(state)
        assert state["model"] == "env"
        draft = app.call("assistant_draft", session=0, text="由宠物预填，等待用户确认")
        assert draft["has_draft"] and not seen
        rejected(app, "assistant_draft", session=0, text="不可覆盖")
        assert not seen
        rejected(app,"assistant_select_model",id="invalid")
        app.call("assistant_select_model",id="env")
        fresh = app.call("assistant_new")
        sid = fresh["session"]
        assert not fresh["has_draft"]
        original, = [s["id"] for s in fresh["sessions"] if s["id"] != sid]
        rejected(app, "assistant_draft", session=original, text="过期的摘录")
        assert app.call("assistant_select", session=original)["has_draft"]
        assert not app.call("assistant_select", session=sid)["has_draft"]
        assert not seen
        rejected(app,"assistant_send",session=sid,model="invalid",text="test")
        rejected(app,"assistant_send",session=sid,model="env",text=" ")
        app.call("assistant_send",session=sid,model="env",text="早班几点开始？")
        assert not wait_done(app)["failed"]
        turns = app.call("assistant_messages",session=sid)["turns"]
        assert turns[0]["assistant"] == "早班九点开始。"
        print("chat",app.call("screenshot")["path"])
        app.call("navigate",page="all")
        app.call("assistant_send",session=sid,model="env",text="继续")
        assert not wait_done(app)["failed"]
        assert len(seen[-1]) == 3 and seen[-1][1]["content"] == turns[0]["assistant"]
        other = app.call("assistant_new")["session"]
        rejected(app,"assistant_send",session=sid,model="env",text="stale")
        assert not app.call("assistant_messages",session=other)["turns"]
        app.call("assistant_send",session=other,model="env",text="停止")
        rejected(app,"assistant_select",session=sid)
        app.call("assistant_stop",session=other)
        app.call("assistant_send",session=other,model="env",text="失败")
        assert wait_done(app)["failed"]
        assert not app.call("assistant_messages",session=other)["turns"]
        app.call("assistant_send", session=other, model="env", text="重新提问")
        assert not wait_done(app)["failed"]
        saved = app.call("assistant_messages", session=other)["turns"]
        assert [turn["user"] for turn in saved] == ["重新提问"]
        app.call("assistant_select",session=sid)
        assert len(app.call("assistant_messages",session=sid)["turns"]) == 2
        app.call("navigate",page="data")
        print("settings",app.call("screenshot")["path"])
    server.shutdown()
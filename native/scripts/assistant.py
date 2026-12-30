"""Minimal JSON Lines client for one explicitly launched GPUI instance."""
import json
import os
from pathlib import Path
import subprocess


class Assistant:
    def __init__(self, *, temporary=True, executable=None):
        target = Path(os.environ.get("CARGO_TARGET_DIR") or
                      Path(os.environ["LOCALAPPDATA"]) / "my-assistant-native" / "target")
        exe = executable or os.environ.get("ASSISTANT_TEST_EXE") or target / "debug" / "assistant-native.exe"
        args = [str(exe), "--control-stdio"]
        if temporary:
            args.append("--temporary")
        self.process = subprocess.Popen(args, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                        encoding="utf-8", errors="strict")
        self.sequence = 0

    def call(self, op, **fields):
        self.sequence += 1
        req = {"id": self.sequence, "command": {"op": op, **fields}}
        line = json.dumps(req, ensure_ascii=False)
        if len(line.encode()) > 65534:
            raise ValueError("Request too long")
        print(line, file=self.process.stdin, flush=True)
        reply = self.process.stdout.readline()
        if not reply:
            raise RuntimeError("Application closed before answering")
        result = json.loads(reply)
        if not result["ok"]:
            raise RuntimeError(result["error"])
        if result["id"] != self.sequence:
            raise RuntimeError("Mismatched response id")
        return result["result"]

    def browser(self, op, **fields):
        return self.call("browser", action={"op": op, **fields})

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.process.stdin.close()
        self.process.wait(timeout=15)
        self.process.stdout.close()


if __name__ == "__main__":
    with Assistant() as app:
        print("API", app.call("describe")["version"])
        app.call("save_todo", text="验证应用内截图")
        app.call("save_note", text="临时调试数据，关闭后丢弃。")
        print(app.call("state"))
        print(app.call("screenshot"))
        app.call("navigate", page="browser")
        app.browser("settings")
        print(app.call("screenshot"))

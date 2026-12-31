"""Exercise file-manager photo navigation in an isolated instance."""
from pathlib import Path
import struct
import sys
import tempfile
import time
import zlib

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from assistant import Assistant


def png(width, height, level=6):
    def chunk(tag, data):
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data))

    header = struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)
    row = b"\0" + bytes.fromhex("E97564") * (width // 2) + bytes.fromhex("4479CC") * (width // 2)
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header)
            + chunk(b"IDAT", zlib.compress(row * height, level=level)) + chunk(b"IEND", b""))


def wait(op="photo_preview_state"):
    for _ in range(600):
        state = app.call(op)
        if not state.get("loading"):
            return state
        time.sleep(.05)
    raise AssertionError(state)


def reject(op, **args):
    try:
        app.call(op, **args)
    except RuntimeError:
        return
    raise AssertionError(op)


with tempfile.TemporaryDirectory() as folder, Assistant() as app:
    root = Path(folder)
    large = png(2000, 1500, level=0)
    assert len(large) > 8 * 1024 * 1024
    (root / "01.png").write_bytes(large)
    (root / "02.txt").write_text("skip")
    (root / "03.png").write_bytes(b"broken")
    (root / "04.PNG").write_bytes(png(8100, 8100))
    app.call("navigate", page="workbench")
    project = app.call("add_project", path=folder)
    app.call("open_project_files", id=project["id"])
    wait("file_browser_state")
    reject("preview_photo", name="../01.png")
    reject("preview_photo", name="02.txt")
    reject("move_photo", next=True)
    app.call("preview_photo", name="01.png")
    state = wait()
    assert (state["index"], state["count"], state["width"], state["height"]) == (0, 3, 2000, 1500)
    print("fit", app.call("screenshot"))
    reject("move_photo", next=False)
    reject("set_photo_zoom", percent=401)
    assert app.call("set_photo_zoom", percent=125)["zoom"] == 125
    print("zoom", app.call("screenshot"))
    reject("edit_photo", action="save")
    reject("edit_photo", action="unknown")
    app.call("edit_photo", action="right")
    rotated = wait()
    assert rotated["edited"] and (rotated["width"], rotated["height"]) == (1500, 2000)
    app.call("edit_photo", action="reset")
    assert not wait()["edited"] and (root / "01.png").read_bytes() == large
    app.call("move_photo", next=True)
    assert wait()["failed"]
    reject("edit_photo", action="mono")
    reject("set_photo_zoom", percent=100)
    app.call("move_photo", next=True)
    state = wait()
    assert state["zoom"] == 0 and (state["width"], state["height"]) == (8100, 8100)
    reject("move_photo", next=True)
    assert not app.call("close_photo_preview")["open"]
    app.call("search", text="04")
    reject("preview_photo", name="01.png")
    app.call("preview_photo", name="04.PNG")
    assert wait()["count"] == 1
    app.call("close_photo_preview")
    assert len(app.call("list_visible")) == 1

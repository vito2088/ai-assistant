"""Exercise local playback with silent, generated media and a temporary database."""
from pathlib import Path
import sys
import struct
import tempfile
import time
import wave

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from assistant import Assistant


def wait(app, test, op="office_preview_state"):
    for _ in range(160):
        state = app.call(op)
        if test(state):
            return state
        time.sleep(.06)
    print(app.call("screenshot"))
    raise AssertionError(state)


def reject(app, **args):
    try:
        app.call("control_media", **args)
    except RuntimeError:
        return
    raise AssertionError(args)



def sample_webm():
    # Two seconds of silent, solid-color VP8 keyframes in a small WebM container.
    def element(tag, payload):
        return bytes.fromhex(tag) + struct.pack(">H", 0x4000 | len(payload)) + payload

    header = element("1A45DFA3", element("4282", b"webm") + element("4287", b"\x02") + element("4285", b"\x02"))
    info = element("1549A966", element("2AD7B1", b"\x0f\x42\x40") +
                   element("4489", struct.pack(">d", 2000)) +
                   element("4D80", b"test") + element("5741", b"test"))
    video = element("E0", element("B0", b"\x01") + element("BA", b"\x01"))
    track = element("AE", element("D7", b"\x01") + element("73C5", b"\x01") +
                    element("83", b"\x01") + element("86", b"V_VP8") + video)
    frame = bytes.fromhex("3001009d012a010001000ec0fe25a400037000000000")
    blocks = b"".join(element("A3", struct.pack(">BhB", 129, t, 128) + frame)
                      for t in range(0, 2000, 100))
    return header + element("18538067", info + element("1654AE6B", track) +
                            element("1F43B675", element("E7", b"\x00") + blocks))


with tempfile.TemporaryDirectory() as tmp, Assistant() as app:
    path = Path(tmp) / "静音样例.wav"
    with wave.open(str(path), "wb") as audio:
        audio.setparams((1, 2, 16000, 0, "NONE", "not compressed"))
        audio.writeframes(bytes(16000 * 2 * 8))
    (path.parent / "样例.webm").write_bytes(sample_webm())
    (path.parent / "损坏.mp4").write_bytes(b"not a movie")
    app.call("navigate", page="workbench")
    project = app.call("add_project", path=tmp)
    app.call("open_project_files", id=project["id"])
    wait(app, lambda s: not s["loading"], "file_browser_state")
    reject(app, playing=True)
    app.call("preview_office", name=path.name)
    state = wait(app, lambda s: not s["loading"])
    print("audio", app.call("screenshot"))
    assert not state["failed"] and not state["video"], state
    assert not state["media"]["playing"] and state["media"]["duration"] == 8
    reject(app, position=9)
    reject(app)
    app.call("control_media", position=3)
    wait(app, lambda s: abs(s["media"]["position"] - 3) < .05)
    app.call("control_media", playing=True)
    wait(app, lambda s: s["media"]["playing"] and s["media"]["position"] > 3.1)
    app.call("control_media", playing=False)
    wait(app, lambda s: not s["media"]["playing"])
    app.call("close_office_preview")
    reject(app, playing=True)
    app.call("preview_office",name="样例.webm")
    state = wait(app,lambda s:not s["loading"])
    assert state["video"] and not state["failed"], state
    app.call("control_media",playing=True)
    wait(app,lambda s:s["media"]["position"]>.1 and not s["failed"])
    app.call("close_office_preview")
    app.call("preview_office", name="损坏.mp4")
    state = wait(app, lambda s: not s["loading"])
    assert state["video"] and state["failed"], state
    app.call("navigate", page="workbench")
    assert not app.call("office_preview_state")["open"]

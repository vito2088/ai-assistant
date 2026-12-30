"""Check the Windows cleanup landing page without scanning files or recycling."""
from pathlib import Path
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from assistant import Assistant


def reject(app, command):
    try:
        app.call(command)
    except RuntimeError:
        return
    raise AssertionError(command)


with Assistant() as app:
    app.call("navigate", page="all")
    reject(app, "open_disk_cleanup")
    app.call("navigate", page="tools")
    assert not app.call("disk_cleanup_state")["open"]
    assert app.call("open_disk_cleanup")["open"]
    for _ in range(200):
        state = app.call("disk_cleanup_state")
        if not state["loading"]:
            break
        time.sleep(.05)
    assert state["open"] and not state["loading"] and not state["scanning"]
    assert state["candidates"] is None and state["selected"] == state["selected_bytes"] == 0
    assert not state["reviewing"] and not state["removing"]
    assert app.call("list_visible") == []
    reject(app, "preview_disk_cleanup")
    print("disk cleanup", app.call("screenshot")["path"])
    app.call("navigate", page="all")
    assert not app.call("disk_cleanup_state")["open"]

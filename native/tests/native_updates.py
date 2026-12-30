"""Validate the native About dialog controls without contacting GitHub."""
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from assistant import Assistant


def rejected(app, command):
    try:
        app.call(command)
    except RuntimeError:
        return
    raise AssertionError(command)


with Assistant() as app:
    app.call("navigate", page="tools")
    state = app.call("native_update_state")
    assert state["product"] == "assistant-native" and state["version"]
    assert state["license"] == "AGPL-3.0" and not state["can_install"]
    assert state["status"] == "idle" and state["latest"] is None
    rejected(app, "preview_native_update")
    app.call("navigate", page="data")
    rejected(app, "cancel_native_update_preview")
    assert app.call("preview_native_update")["status"] == "preview"
    rejected(app, "preview_native_update")
    assert app.call("cancel_native_update_preview")["status"] == "idle"
    assert app.call("native_update_state") == state
    print("offline update preview passed")

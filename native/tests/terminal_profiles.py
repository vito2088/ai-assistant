"""Check profile UI and preferences without starting a session or contacting any host."""
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from assistant import Assistant


with Assistant() as app:
    assert not app.call("terminal_profiles")["open"]
    for page, args in [("tools", {}), ("terminal", {"id": 9999})]:
        app.call("navigate", page=page)
        try:
            app.call("open_terminal_profiles", **args)
        except RuntimeError:
            pass
        else:
            raise AssertionError("Invalid profile selection accepted")
    state = app.call("open_terminal_profiles")
    assert state["open"] and state["items"] == [] and not state["failed"]
    assert state["editing"] is None and state["confirm_delete"] is None
    assert (state["font_size"], state["scrollback"]) == (13, 3000)
    for size, rows in [(10, 500), (24, 10000), (13, 3000)]:
        state = app.call("set_terminal_display", font_size=size, scrollback=rows)
        assert (state["font_size"], state["scrollback"]) == (size, rows)
    for size, rows in [(9, 3000), (25, 3000), (13, 499), (13, 10001)]:
        try:
            app.call("set_terminal_display", font_size=size, scrollback=rows)
        except RuntimeError:
            pass
        else:
            raise AssertionError("Invalid terminal setting accepted")
    assert app.call("terminal_profiles") == state
    for enabled in (True, False):
        assert app.call("set_terminal_light", light=enabled)["light"] == enabled
        app.call("set_terminal_sidebar", open=enabled)
        assert app.call("terminal_profiles")["sidebar"] == enabled
    assert app.call("list_terminals") == []
    try:
        app.call("refresh_terminal_git", id=9999)
    except RuntimeError:
        pass
    else:
        raise AssertionError("unknown terminal accepted for Git refresh")
    assert app.call("remote_state")["transfer"] is None
    print("profiles", app.call("screenshot")["path"])

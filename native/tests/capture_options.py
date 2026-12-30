"""Temporary settings only. No desktop capture, color sampling or recording."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from assistant import Assistant


def reject(**options):
    try:
        app.call("configure_capture", **options)
    except RuntimeError:
        return
    raise AssertionError(options)


with Assistant() as app:
    app.call("navigate", page="workbench")
    assert app.call("shortcut_state") == {"screenshot": "Alt+Z", "recording": "Ctrl+Alt+R"}
    assert not app.call("desktop_state")["hotkeys"]
    reject(delay=3)
    app.call("navigate", page="tools")
    assert app.call("color_picker_state") == {"active": False, "count": 0}
    assert app.call("app_shortcuts_state") == {"open": False}
    reject(hide_helper=True)
    print("apps", app.call("screenshot")["path"])
    for panel in ("recording", "screenshot"):
        result = app.call("capture_panel", panel=panel)
        assert result["panel"] == panel and not result["active"]
        assert app.call("list_visible") == []
        assert result["options"]["hide_recording"]
        assert not result["options"]["hide_screenshot"]
        print(panel, app.call("screenshot")["path"])
    assert app.call("configure_capture", hide_helper=True)["options"]["hide_screenshot"]
    app.call("capture_panel", panel="recording")
    result = app.call("configure_capture", delay=10, hide_helper=False)
    assert result["options"]["delay"] == 10
    assert result["options"]["hide_screenshot"] and not result["options"]["hide_recording"]
    assert app.call("capture_panel", panel="home")["panel"] == "home"
    result = app.call("configure_capture", delay=5, fps=60, cursor=False)
    assert result == app.call("capture_state")
    assert not result["active"] and not result["recording"] and result["progress"] is None
    assert not result["drafts_open"] and result["drafts_count"] is None
    options = result["options"]
    assert options["delay"] == 5 and options["fps"] == 60 and not options["cursor"]
    assert not options["keep"] and not options["auto_ocr"]
    assert not options["auto_translate"] and not result["videos_open"]
    assert not options["custom_screenshot_directory"] and not options["custom_recording_directory"]
    assert "screenshot_directory" not in options and "video_dir" not in options
    reject(delay=3, fps=25)
    reject(delay=7)
    assert app.call("capture_state") == result
    app.call("capture_panel", panel="recording")
    app.call("configure_feature", feature="recording", visible=False)
    assert app.call("capture_state")["panel"] == "home"
    try:
        app.call("capture_panel", panel="recording")
    except RuntimeError:
        pass
    else:
        raise AssertionError("Disabled recording panel opened")
    reject(fps=15)
    app.call("configure_feature", feature="screenshot", visible=False)
    reject()
    assert app.call("capture_state") == result

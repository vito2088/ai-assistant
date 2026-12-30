"""Check drive inventory on a temporary instance without browsing user folders."""
from pathlib import Path
import sys
import tempfile
import time

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from assistant import Assistant


def wait(app):
    for _ in range(300):
        state = app.call("file_drives")
        assert state["open"]
        if not state["loading"]:
            assert not state["failed"]
            rows = state["drives"]
            assert rows and len(rows) == len({row["id"] for row in rows})
            for row in rows:
                assert set(row) == {"id", "kind", "available_bytes", "total_bytes", "low_space"}
                assert row["kind"] in {"local", "removable", "optical", "network", "other", "filesystem"}
                available, total = row["available_bytes"], row["total_bytes"]
                if available is None:
                    assert total is None and not row["low_space"]
                else:
                    assert row["kind"] == "local" and 0 <= available <= total and total > 0
                    assert row["low_space"] == (10 * available < total)
            return state
        time.sleep(.05)
    raise AssertionError("Drive refresh timed out")


def reject_refresh(app):
    state = app.call("file_drives")
    assert not state["open"] and not state["drives"] and not state["visible_ids"]
    try:
        app.call("refresh_file_drives")
    except RuntimeError:
        return
    raise AssertionError("Drive refresh accepted outside This PC")


with tempfile.TemporaryDirectory() as tmp, Assistant() as app:
    schema = str(app.call("describe")["schema"])
    assert "refresh_file_drives" in schema and "file_drives" in schema
    app.call("navigate", page="workbench")
    reject_refresh(app)
    folder = app.call("add_project", path=tmp)
    app.call("navigate", page="files")
    state = wait(app)
    ids = [row["id"] for row in state["drives"]]
    assert state["visible_ids"] == ids
    app.call("search", text=f"  {ids[0].lower()}  ")
    assert ids[0] in app.call("file_drives")["visible_ids"]
    app.call("search", text="missing-drive-" * 10)
    assert app.call("file_drives")["visible_ids"] == []
    tab = app.call("file_tabs")["active"]
    assert app.call("refresh_file_drives")["loading"]
    assert not wait(app)["visible_ids"]
    assert app.call("list_visible") == []
    app.call("new_file_tab")
    assert wait(app)["visible_ids"]
    app.call("open_project_files", id=folder["id"])
    for _ in range(100):
        if not app.call("file_browser_state")["loading"]:
            break
        time.sleep(.05)
    reject_refresh(app)
    assert app.call("toggle_drive_picker", open=True)["drive_picker"]
    time.sleep(.3)
    print("drive-picker",app.call("screenshot"))
    assert not app.call("toggle_drive_picker", open=False)["drive_picker"]
    app.call("select_file_tab", id=tab)
    try:
        app.call("toggle_drive_picker", open=True)
    except RuntimeError:
        pass
    else:
        raise AssertionError("Drive picker outside a folder")
    assert not wait(app)["visible_ids"]
    assert app.call("file_tabs")["active"] == tab
    app.call("search", text="")
    state = wait(app)
    assert state["visible_ids"] == [row["id"] for row in state["drives"]]
    print("drives", app.call("screenshot"))

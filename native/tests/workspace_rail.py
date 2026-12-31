"""Integration coverage of the native sidebar, using only a temporary instance."""
from pathlib import Path
import sys
import tempfile
import time

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from assistant import Assistant


def reject(app, op, **arguments):
    try:
        app.call(op, **arguments)
    except RuntimeError:
        return
    raise AssertionError(f"unexpected success for {op}")


def ready(app):
    for _ in range(100):
        if not app.call("file_browser_state")["loading"]:
            return
        time.sleep(.05)
    raise AssertionError("project folder did not finish loading")


def main():
    with tempfile.TemporaryDirectory() as temp, Assistant() as app:
        app.call("navigate", page="notes")
        nav = app.call("navigation")
        assert nav["active"] == "document"
        assert not any(g["group"] == "document" for g in nav["opened"])
        app.call("navigate", page="home")
        reject(app, "set_open_group", group="missing")
        reject(app, "set_file_places", visible=True)
        reject(app, "pin_application", group="settings", pinned=True)
        reject(app, "open_project_tab", id=-1)
        nav = app.call("pin_application", group="terminal", pinned=True)
        assert next(g for g in nav["groups"] if g["id"] == "terminal")["pinned"]
        app.call("pin_application", group="terminal", pinned=False)
        tabs = []
        for name in ("alpha", "beta"):
            folder = Path(temp) / name
            folder.mkdir()
            project = app.call("add_project", path=str(folder))
            tab = app.call("open_project_tab", id=project["id"])
            ready(app)
            assert tab["active"] not in tabs
            tabs.append(tab["active"])
            assert app.call("open_project_tab", id=project["id"]) == tab
        assert app.call("set_file_places", visible=True)["file_places"]
        assert not app.call("set_file_places", visible=False)["file_places"]
        nav = app.call("set_open_group", group="workbench")
        assert temp not in str(nav)
        assert {"group": "workbench", "count": 2, "expanded": True} in nav["opened"]
        print("projects", app.call("screenshot"))
        app.call("set_sidebar", collapsed=True)
        assert not any(g["expanded"] for g in app.call("navigation")["opened"])
        nav = app.call("set_open_group", group="workbench")
        assert {"group": "workbench", "count": 2, "expanded": True} in nav["opened"]
        assert app.call("state")["sidebar_collapsed"]
        time.sleep(.25)
        print("collapsed", app.call("screenshot"))
        app.call("close_file_tab", id=tabs[0])
        app.call("navigate", page="browser")
        app.browser("new_tab")
        nav = app.call("set_open_group", group="browser")
        assert sum(g["expanded"] for g in nav["opened"]) == 1
        assert {"group": "browser", "count": 2, "expanded": True} in nav["opened"]
        assert {"group": "workbench", "count": 1, "expanded": False} in nav["opened"]
        assert not any(g["expanded"] for g in app.call("set_open_group", group=None)["opened"])
        app.call("navigate", page="home")
        print("home", app.call("screenshot"))


if __name__ == "__main__":
    main()

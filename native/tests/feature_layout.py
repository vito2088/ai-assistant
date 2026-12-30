"""Visibility, ordering, fallback and protection of real user data."""
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from assistant import Assistant

with Assistant() as app:
    def group(name):
        return next(g for g in app.call("navigation")["groups"] if g["id"] == name)
    def reject(op, **params):
        try:
            app.call(op, **params)
        except RuntimeError:
            return
        raise AssertionError(op)
    def set_feature(feature, **params):
        app.call("configure_feature", feature=feature, **params)

    assert not app.call("backup_state")["available"]
    reject("backup_now")
    app.call("navigate", page="all")
    app.call("set_compact", compact=True)
    set_feature("note", position=0)
    assert group("document")["pages"][0]["page"] == "notes"
    set_feature("todo", visible=False)
    assert app.call("state")["page"] == "notes"
    assert not app.call("state")["compact"]
    reject("navigate", page="agenda")
    reject("select_day", date="2026-01-01")
    set_feature("note", visible=False)
    assert not group("document")["visible"]
    app.call("configure_group",group="document",visible=True)
    assert all(f["visible"] for f in group("document")["features"])
    assert group("document")["features"][0]["id"] == "note"
    app.call("navigate",page="tools")
    set_feature("reminder",position=0)
    assert app.call("list_visible")[0]["page"] == "reminders"
    set_feature("reminder",visible=False)
    assert not any(item["page"] == "reminders" for item in app.call("list_visible"))
    set_feature("diskCleanup",visible=False)
    assert len(app.call("list_visible")) == 7
    reject("configure_feature",feature="settings",visible=False)
    reject("configure_feature",feature="note",position=2)
    for g in app.call("navigation")["groups"]:
        if g["id"] != "settings":
            app.call("configure_group",group=g["id"],visible=False)
    assert app.call("state")["page"] == "data"
    assert group("settings")["visible"]
    app.call("configure_group",group="tools",visible=True)
    assert len(group("tools")["pages"]) == 3

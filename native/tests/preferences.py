"""Use a temporary instance to check UI preferences, validation, and stale saves."""
import json
from planner import Assistant, rejected


with Assistant() as app:
    before = app.call("read_settings_json")
    for key in ("editing", "external_copy", "external_preview", "busy"):
        assert before[key] is False
    assert "path" not in before and "draft" not in before
    rejected(app, "read_settings_json", path="external.json")
    rejected(app, "read_settings_json", editor="notepad.exe")
    original = json.loads(before["content"])
    assert set(original) == {
        "version", "dark", "language", "compact", "sidebar_collapsed",
        "sidebar_metrics_visible", "terminal_light", "terminal_sidebar", "todo_timeline",
    }
    assert before["defaults"] == before["content"]
    changed = dict(original, dark=True, language="es", compact=True, terminal_light=True,
                   sidebar_metrics_visible=False, sidebar_collapsed=True,
                   terminal_sidebar=True, todo_timeline="month")
    raw = json.dumps(changed)
    valid = app.call("validate_settings_json", content=raw)
    assert json.loads(valid["content"]) == changed
    rejected(app, "save_settings_json", content=raw, expected=before["content"])
    app.call("navigate", page="data")
    for bad in [
        "{}", "[]", "{", " " * 8193, json.dumps(dict(changed, language="fr")),
        json.dumps(dict(changed, dark="true")), json.dumps(dict(changed, version=2)),
        json.dumps(dict(changed, todo_timeline="year")),
        json.dumps(dict(changed, shared_models_v1={})),
        json.dumps(dict(changed, external_editor="not-a-path")),
        json.dumps(dict(changed, external_copy=True)),
        json.dumps(dict(changed, launch_command="invalid")),
        raw.replace('"dark": true', '"dark": true, "dark": false'),
    ]:
        rejected(app, "validate_settings_json", content=bad)
        rejected(app, "save_settings_json", content=bad, expected=before["content"])
        assert app.call("read_settings_json")["content"] == before["content"]
    saved = app.call("save_settings_json", content=raw, expected=before["content"])
    assert not saved["external_copy"] and not saved["external_preview"]
    assert saved["content"] == valid["content"]
    assert app.call("state")["compact"] and app.call("state")["sidebar_collapsed"]
    assert not app.call("system_metrics")["visible"]
    rejected(app, "save_settings_json", content=before["content"], expected=before["content"])
    assert app.call("read_settings_json")["content"] == saved["content"]
    restored = app.call("save_settings_json", content=before["defaults"], expected=saved["content"])
    assert restored["content"] == before["content"]
    assert not app.call("state")["compact"]

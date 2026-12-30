"""Only open and cancel launch/delete dialogs. Never launch a program."""
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from assistant import Assistant


def reject(app, op, **fields):
    try:
        app.call(op, **fields)
    except RuntimeError:
        return
    raise AssertionError(op)


with tempfile.TemporaryDirectory() as root, tempfile.TemporaryDirectory() as other, Assistant() as app:
    app.call("navigate", page="workbench")
    pid = app.call("add_project", path=root)["id"]
    app.call("select_machine", name="Laptop", create=True)
    app.call("map_project", id=pid, path=other)
    result = app.call("rename_machine", name="Laptop", new_name="Office")
    assert result["active"] == "Office" and result["profiles"] == ["Office"]
    assert app.call("list_projects")[0]["mapped"]
    reject(app, "rename_machine", name="Office", new_name="")
    reject(app, "prompt_delete_machine", name="Office")
    reject(app, "open_project_launcher", id=-1)
    check = app.call("open_project_launcher", id=pid)
    assert check == app.call("project_dialog_state") and check["kind"] == "launcher"
    assert root not in str(check) and other not in str(check)
    reject(app, "select_machine", name="")
    reject(app, "unlink_project", id=pid)
    print("launcher", app.call("screenshot"))
    assert not app.call("close_project_dialog")["open"]
    project = app.call("list_projects")[0]
    assert project["last_opened"] is None and project["launcher"] == "default"
    app.call("select_machine", name="")
    assert app.call("prompt_delete_machine", name="Office")["kind"] == "delete_profile"
    app.call("close_project_dialog")
    assert app.call("machine_profiles")["profiles"] == ["Office"]
    assert Path(root).is_dir() and Path(other).is_dir()

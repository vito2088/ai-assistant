"""Exercise conflict choices without committing a paste."""
from pathlib import Path
import sys
import tempfile
import time

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from assistant import Assistant


def idle(app, command, field):
    for _ in range(100):
        state = app.call(command)
        if not state[field]:
            return state
        time.sleep(.04)
    raise AssertionError(command)


with tempfile.TemporaryDirectory() as root, Assistant() as app:
    app.call("navigate", page="workbench")
    ids = []
    for name in ["项目资料", "归档"]:
        path = Path(root) / name
        folder = path / "设计稿" / "首页"
        folder.mkdir(parents=True)
        (folder / "布局说明.md").write_text(name, encoding="utf-8")
        (folder / "色板.json").write_text(name, encoding="utf-8")
        ids.append(app.call("add_project", path=str(path))["id"])
    app.call("open_project_files", id=ids[0])
    idle(app, "file_browser_state", "loading")
    app.call("stage_files", names=["设计稿"], cut=False)
    app.call("open_project_files", id=ids[1])
    idle(app, "file_browser_state", "loading")
    app.call("preview_paste")
    state = idle(app, "file_clipboard", "checking")
    assert state["merges"] == 2 and state["conflicts"] == 2 and state["replacing"] == 0, state
    state = app.call("set_paste_conflict", name=r"设计稿\首页\色板.json", skip=True)
    assert state["skipped"] == 1
    time.sleep(.35)
    print("merge", app.call("screenshot"))
    app.call("clear_file_clipboard")
    assert not app.call("file_clipboard")["preview"]
    assert (folder / "布局说明.md").read_text(encoding="utf-8") == "归档"

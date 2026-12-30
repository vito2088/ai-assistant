"""Preview native file dialogs without committing any disk changes."""
from pathlib import Path
import sys
import tempfile
import time

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from assistant import Assistant


def reject(app, op, **args):
    try:
        app.call(op, **args)
    except RuntimeError:
        return
    raise AssertionError((op, args))


with tempfile.TemporaryDirectory() as tmp, Assistant() as app:
    folder = Path(tmp)
    (folder / "资料").mkdir()
    note = folder / "项目说明.md"
    note.write_text("保留原内容", encoding="utf-8")
    app.call("navigate", page="workbench")
    project = app.call("add_project", path=tmp)
    app.call("open_project_files", id=project["id"])
    for _ in range(100):
        if not app.call("file_browser_state")["loading"]:
            break
        time.sleep(.05)
    assert len(app.call("list_visible")) == 2
    for name in ["../other", "nul.txt", "", note.name, "资料"]:
        reject(app, "preview_file_create", directory=False, name=name)
    for directory, name in [(True,"图片"), (False,"会议纪要.md")]:
        result = app.call("preview_file_create", directory=directory, name=name)
        assert result["mode"] == ("create_folder" if directory else "create_file")
        assert app.call("list_visible") == []
        reject(app,"preview_recycle", names=[note.name])
        time.sleep(.2)
        print("create", app.call("screenshot"))
        app.call("cancel_file_names")
        assert not (folder / name).exists()
    reject(app, "cancel_recycle")
    for names in [[], [".."], ["资料","资料"], ["未知"]]:
        reject(app, "preview_recycle", names=names)
    result = app.call("preview_recycle", names=["资料", note.name])
    assert result["confirming"] and result["count"] == 2
    reject(app, "preview_file_create", directory=True)
    reject(app, "new_file_tab")
    assert app.call("list_visible") == []
    time.sleep(.2)
    print("recycle", app.call("screenshot"))
    result = app.call("cancel_recycle")
    assert not result["confirming"] and result["count"] == 2
    assert len(app.call("list_visible")) == 2
    assert note.read_text(encoding="utf-8") == "保留原内容"

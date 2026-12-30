"""Selection never includes names hidden by filtering or pagination."""
from pathlib import Path
import sys
import tempfile
import time

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from assistant import Assistant


def reject(app, names):
    try:
        app.call("select_files", names=names)
    except RuntimeError:
        return
    raise AssertionError(names)


with tempfile.TemporaryDirectory() as tmp, Assistant() as app:
    directory = Path(tmp)
    for name in ["工作资料", "设计稿"]:
        (directory / name).mkdir()
    for name in ["项目说明.md", "项目计划.xlsx", "会议纪要.txt", "接口文档.pdf"]:
        (directory / name).write_text("test", encoding="utf-8")
    reject(app, ["工作资料"])
    app.call("navigate", page="workbench")
    project = app.call("add_project", path=tmp)
    app.call("open_project_files", id=project["id"])
    for _ in range(100):
        if not app.call("file_browser_state")["loading"]:
            break
        time.sleep(.05)
    selected = app.call("select_files", names=["项目说明.md", "项目计划.xlsx", "设计稿"])
    assert selected["count"] == 3
    assert selected["file_bytes"] == 8 and selected["folders"] == 1 and not selected["unknown_sizes"]
    reject(app, [".."])
    reject(app, ["项目说明.md", "项目说明.md"])
    assert app.call("file_selection")["count"] == 3
    time.sleep(.25)
    print("selection", app.call("screenshot"))
    app.call("search", text="项目")
    assert app.call("file_selection")["count"] == 2
    reject(app, ["设计稿"])
    app.call("search", text="项目计划")
    assert app.call("file_selection")["count"] == 1
    app.call("search", text="")
    assert app.call("file_selection")["count"] == 1
    assert app.call("select_page_files")["count"] == 6
    assert app.call("select_files", names=[])["count"] == 0
    for i in range(102):
        (directory / f"{i:03}.txt").touch()
    app.call("open_project_files", id=project["id"])
    for _ in range(100):
        if not app.call("file_browser_state")["loading"]:
            break
        time.sleep(.05)
    assert app.call("select_page_files")["count"] == 100
    app.call("search", text=".txt")
    assert app.call("file_selection")["count"] <= 100
    app.call("search", text="missing")
    assert app.call("file_selection")["count"] == 0

    for name in ["..", "工作资料", "001.txt"]:
        try:
            app.call("add_folder_to_editor", child=name)
        except RuntimeError:
            pass
        else:
            raise AssertionError("accepted hidden or invalid folder")
    app.call("search",text="")
    for op in ["set_editor_search","set_editor_wrap","prompt_editor_line"]:
        params={"open":True} if op=="set_editor_search" else {"enabled":True} if op=="set_editor_wrap" else {}
        try:
            app.call(op,**params)
        except RuntimeError:
            pass
        else:
            raise AssertionError("editor tool available on Files page")
    app.call("select_files",names=["工作资料","001.txt"])
    try:
        app.call("add_selected_folders_to_editor")
    except RuntimeError:
        pass
    else:
        raise AssertionError("accepted mixed selection")
    result=app.call("add_folder_to_editor",child="工作资料")
    assert result["tree"]["roots"]==1 and result["tree"]["visible"]
    app.call("navigate",page="files")
    assert app.call("add_folder_to_editor")["tree"]["roots"]==2

    app.call("navigate",page="files")
    app.call("select_files",names=["工作资料","设计稿"])
    print("folders",app.call("screenshot"))
    assert app.call("add_selected_folders_to_editor")["tree"]["roots"]==3


def wait_files(app):
    for _ in range(100):
        state = app.call("file_browser_state")
        if not state["loading"]:
            return state
        time.sleep(.05)
    raise AssertionError("File list timeout")


with tempfile.TemporaryDirectory() as tmp, Assistant() as app:
    root = Path(tmp)
    app.call("navigate", page="workbench")
    ids = []
    for relative in ("a/Zulu", "z/alpha", "b/Beta"):
        folder = root / relative
        folder.mkdir(parents=True)
        ids.append(app.call("add_project", path=str(folder))["id"])
    assert app.call("project_view")["order"] == "default"
    assert app.call("project_view")["pinned"] == ids[::-1]
    assert app.call("manage_project_pins")["ids"] == ids[::-1]
    assert app.call("set_project_pin", id=ids[-1], selected=False)["ids"] == ids[-2::-1]
    assert app.call("set_project_pin", id=ids[-1], selected=True)["ids"] == [ids[1], ids[0], ids[2]]
    try:
        app.call("set_project_pin", id=-1, selected=True)
    except RuntimeError:
        pass
    else:
        raise AssertionError("Unknown project accepted")
    print("project-pins", app.call("screenshot"))
    app.call("close_project_dialog")
    assert app.call("project_view")["pinned"] == ids[::-1]
    app.call("favorite_project", id=ids[0], favorite=True)
    assert app.call("project_view")["pinned"] == ids[:1]
    app.call("favorite_project", id=ids[0], favorite=False)
    assert app.call("refresh_project_status")["queued"] <= 3
    for order, indices in (("name", [1, 2, 0]), ("path", [0, 2, 1]), ("recent", [2, 1, 0])):
        expected = [ids[i] for i in indices]
        assert app.call("sort_projects", order=order)["ids"] == expected
        assert [p["id"] for p in app.call("list_visible")] == expected
    app.call("sort_projects", order="name")
    print("project-order", app.call("screenshot"))
    app.call("search", text="Zulu")
    assert app.call("project_view")["ids"] == ids[:1]
    assert app.call("project_view")["pinned"] == []
    app.call("search", text="")
    folder = root / "a/Zulu"
    (folder / "照片.JPG").mkdir()
    samples = dict(documents="记录.MD", images="照片.PNG", media="演示.mp4",
                   archives="资料.tar.gz", code="main.RS")
    for name in [*samples.values(), "LICENSE"]:
        (folder / name).write_bytes(b"test")
    app.call("open_project_files", id=ids[0])
    assert wait_files(app)["filter"] == "all"
    assert app.call("select_page_files")["count"] == 7
    for kind, name in dict(folders="照片.JPG", **samples).items():
        assert app.call("filter_files", filter=kind)["filter"] == kind
        assert [r["name"] for r in app.call("list_visible")] == [name]
        if kind == "folders":
            assert app.call("file_selection")["folders"] == 1
        else:
            assert app.call("file_selection")["count"] == 0
    reject(app, ["照片.PNG"])
    app.call("filter_files", filter="files")
    assert app.call("select_page_files")["file_bytes"] == 24
    app.call("search", text="照片")
    assert app.call("file_selection")["count"] == 1
    app.call("search", text="")
    print("file-filter", app.call("screenshot"))
    tab = app.call("file_tabs")["active"]
    app.call("new_file_tab")
    assert wait_files(app)["filter"] == "all"
    try:
        app.call("filter_files", filter="images")
    except RuntimeError:
        pass
    else:
        raise AssertionError("Filter outside a directory")
    app.call("select_file_tab", id=tab)
    assert wait_files(app)["filter"] == "files"
    assert len(app.call("list_visible")) == 6

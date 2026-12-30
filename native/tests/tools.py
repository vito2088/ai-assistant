"""Exercise the native tools and project search without launching another app."""
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from assistant import Assistant


def refresh(app, project_id):
    app.call("refresh_project_branch", id=project_id)
    deadline = time.monotonic() + 5
    while time.monotonic() < deadline:
        git = next(p["git"] for p in app.call("list_projects") if p["id"] == project_id)
        if git["status"] != "loading":
            return git
        time.sleep(0.05)
    raise AssertionError("Branch query timed out")


def check_browser(app, first, second):
    def wait_for_folder():
        for _ in range(100):
            state = app.call("file_browser_state")
            if not state["loading"]:
                return state
            time.sleep(0.05)
        raise AssertionError("Folder read timed out")

    assert not app.call("recycle_bin_state")["open"]
    for op, args in [("refresh_recycle_bin", {}), ("close_recycle_bin", {}),
                     ("select_terminal", {"id": 999}), ("open_project_files", {"id": -1}),
                     ("file_history", {"forward": False})]:
        try:
            app.call(op, **args)
        except RuntimeError:
            continue
        raise AssertionError(op)
    for open_ in (False, True):
        assert app.call("set_terminal_sidebar", open=open_) == {"open": open_}
    app.call("open_project_files", id=first)
    assert not wait_for_folder()["back"]
    original = app.call("list_visible")
    assert original
    assert not app.call("archive_state")["running"]
    for op, args in [("preview_archive", {"names":["Cargo.toml"],"extract":True}),
                     ("preview_archive", {"names":[".."],"extract":False}),
                     ("cancel_archive", {})]:
        try:
            app.call(op, **args)
        except RuntimeError:
            continue
        raise AssertionError(op)
    archive = app.call("preview_archive", names=["Cargo.toml","src"], extract=False)
    assert archive["preview"] and archive["count"] == 2
    assert app.call("list_visible") == []
    print("zip",app.call("screenshot"))
    assert not app.call("cancel_archive")["preview"]
    assert app.call("list_visible") == original
    child = next(item["name"] for item in original if item["directory"])
    assert app.call("set_folder_favorite", favorite=True)["current"]
    assert app.call("set_folder_favorite", favorite=True)["favorites"] == 1
    assert app.call("set_folder_favorite", child=child, favorite=True)["favorites"] == 2
    assert app.call("manage_folder_favorites")["rows"] == 2
    assert app.call("file_names_state")["mode"] == "favorites"
    print(app.call("screenshot"))
    assert app.call("cancel_file_names")["mode"] is None
    assert app.call("set_folder_favorite", child=child, favorite=False)["favorites"] == 1
    assert app.call("set_folder_favorite", favorite=False)["favorites"] == 0
    for op, args in [("manage_folder_favorites", {}), ("cancel_file_names", {}),
                     ("set_folder_favorite", {"child": "..", "favorite": True}),
                     ("preview_file_rename", {"names": [child, child]}),
                     ("preview_file_rename", {"names": ["../outside"]})]:
        try:
            app.call(op, **args)
        except RuntimeError:
            continue
        raise AssertionError(op)
    names = [r["name"] for r in original[:2]]
    assert app.call("preview_file_rename", names=names)["mode"] == "rename"
    assert app.call("file_names_state")["rows"] == 2
    print(app.call("screenshot"))
    app.call("cancel_file_names")
    assert app.call("list_visible") == original
    for column in ("modified", "type", "size", "name"):
        for desc in (True, False):
            state = app.call("sort_files", column=column, descending=desc)
            assert state["column"] == column and state["descending"] == desc
            rows = app.call("list_visible")
            assert sorted(r["name"] for r in rows) == sorted(r["name"] for r in original)
            flags = [r["directory"] for r in rows]
            assert flags == sorted(flags, reverse=True)
    assert app.call("list_visible") == original
    try:
        app.call("sort_files", column="invalid", descending=False)
    except RuntimeError:
        pass
    else:
        raise AssertionError("Invalid sort column accepted")
    app.call("open_project_files", id=second)
    assert wait_for_folder()["back"]
    app.call("file_history", forward=False)
    assert wait_for_folder()["forward"]
    assert app.call("list_visible") == original
    app.call("file_history", forward=True)
    assert not wait_for_folder()["forward"]
    initial = app.call("file_tabs")["active"]
    app.call("search", text="Cargo.toml")
    filtered = app.call("list_visible")
    assert filtered
    for op, args in [("preview_paste", {}), ("stage_files", {"names":[".."],"cut":True}),
                     ("stage_files", {"names":["Cargo.toml"]*2,"cut":False})]:
        try:
            app.call(op, **args)
        except RuntimeError:
            continue
        raise AssertionError(op)
    assert app.call("stage_files", names=["Cargo.toml"], cut=False)["count"] == 1
    tab = app.call("new_file_tab")["active"]
    assert tab != initial and not app.call("list_visible")
    print(app.call("screenshot"))
    app.call("open_project_files", id=first)
    assert not wait_for_folder()["back"]
    app.call("sort_files", column="size", descending=True)
    print(app.call("screenshot"))
    assert not app.call("file_clipboard")["cut"]
    assert app.call("preview_paste")["preview"]
    assert app.call("set_paste_conflict", name="Cargo.toml", skip=True)["skipped"] == 1
    assert app.call("set_paste_conflict", name="Cargo.toml", skip=False)["skipped"] == 0
    try:
        app.call("set_paste_conflict", name="unknown", skip=True)
        raise AssertionError("Unknown conflict accepted")
    except RuntimeError:
        pass
    print("paste",app.call("screenshot"))
    assert app.call("clear_file_clipboard")["count"] == 0
    assert app.call("stage_files", names=["Cargo.toml"], cut=True)["cut"]
    assert not app.call("clear_file_clipboard")["preview"]
    assert app.call("file_clipboard")["count"] == 0
    app.call("select_file_tab", id=initial)
    assert wait_for_folder()["back"]
    assert app.call("list_visible") == filtered
    app.call("select_file_tab", id=tab)
    assert wait_for_folder()["column"] == "size"
    assert app.call("close_file_tab", id=initial)["ids"] == [tab]
    replacement = app.call("close_file_tab", id=tab)
    assert len(replacement["ids"]) == 1 and replacement["active"] != tab
    try:
        app.call("select_file_tab", id=tab)
        raise AssertionError("Closed tab still selectable")
    except RuntimeError:
        pass
    app.call("navigate", page="workbench")


with Assistant() as app:
    assert app.call("appearance")=={"dark":False,"language":"zh-CN"}
    assert app.call("set_appearance",dark=True,language="en")["dark"]
    app.call("navigate",page="data")
    print(app.call("screenshot"))
    try:
        app.call("set_appearance",dark=False,language="invalid")
        raise AssertionError("unknown language")
    except RuntimeError:
        pass
    assert app.call("appearance")["language"]=="en"
    app.call("set_appearance",dark=False,language="es")
    app.call("set_appearance",dark=False,language="zh-CN")
    app.call("navigate",page="all")
    nav = app.call("navigation")
    assert "legacy" not in str(nav)
    assert app.call("list_terminals") == []
    assert app.call("system_metrics")["visible"]
    assert not app.call("set_system_metrics", visible=False)["visible"]
    assert app.call("system_metrics")["memory_total"] is None
    app.call("set_system_metrics", visible=True)
    for _ in range(100):
        if app.call("system_metrics")["memory_total"]:
            break
        time.sleep(0.05)
    assert app.call("system_metrics")["memory_total"] > 0
    assert not any(app.call("desktop_state").values())
    assert app.call("shortcut_state")=={"screenshot":"Alt+Z","recording":"Ctrl+Alt+R"}
    assert not app.call("disk_state")["active"]
    assert not app.call("capture_state")["active"]
    assert not app.call("remote_state")["busy"]
    assert app.call("file_selection")["count"]==0
    assert not app.call("assistant_state")["running"]
    assert not app.call("editor_state")["open"]
    assert app.call("editor_state")["tabs"] == []
    try:
        app.call("select_editor_tab", id=999)
    except RuntimeError:
        pass
    else:
        raise AssertionError("Unknown editor tab accepted")
    reminder = app.call("add_reminder", text="check", minutes=10)
    assert app.call("list_reminders")[0]["id"] == reminder["id"]
    for group in nav["groups"]:
        for item in group["pages"]:
            app.call("navigate", page=item["page"])
            assert app.call("navigation")["active"] == group["id"]
    app.call("navigate", page="tools")
    assert [item["label"] for item in app.call("list_visible")] == [
        "截图", "录屏", "计算器", "提醒", "取色", "一键灭屏", "绘画", "大文件清理", "磁盘管理", "系统应用"]
    app.call("search", text="计算器")
    assert app.call("list_visible") == [{"label": "计算器", "page": "calculator"}]
    app.call("search", text="")
    print(app.call("screenshot"))
    app.call("navigate", page="calculator")
    assert app.call("calculator_state") == dict(last=None, preview=None, showing_result=False)
    try:
        app.call("insert_last_result")
    except RuntimeError:
        pass
    else:
        raise AssertionError("Ans should require a previous result")
    for i in range(9):
        assert app.call("calculate", expression=f"{i}×10")["result"] == str(i * 10)
    assert app.call("calculate", expression="(125+75)×15%")["result"] == "30"
    try:
        app.call("calculate", expression="1/0")
    except RuntimeError:
        pass
    else:
        raise AssertionError("Division by zero succeeded")
    history = app.call("calculator_history")
    assert len(history) == 8 and history[0]["result"] == "30"
    print(app.call("screenshot"))
    app.call("navigate", page="workbench")
    root = Path(__file__).resolve().parents[1]
    for path in [root / "protocol", root / "core"]:
        app.call("add_project", path=str(path))
    app.call("search", text="PROTOCOL")
    item, = app.call("list_visible")
    assert Path(item["path"]).name == "protocol"
    assert len(app.call("list_projects")) == 2
    assert app.call("machine_profiles")["profiles"]==[]
    app.call("select_machine",name="Laptop",create=True)
    app.call("map_project",id=item["id"],path=str(root))
    assert any(p["mapped"] for p in app.call("list_projects"))
    app.call("select_machine",name="")
    assert not any(p["mapped"] for p in app.call("list_projects"))
    app.call("group_project",id=item["id"],machine="办公机",workspace="演示")
    app.call("search",text="演示")
    assert app.call("list_visible")[0]["machine"]=="办公机"
    try:
        app.call("group_project",id=item["id"],machine="x"*41,workspace="")
        raise AssertionError("oversize group")
    except RuntimeError:
        pass
    assert refresh(app, item["id"])["status"] == "no_repository"
    assert app.call("list_visible")[0]["git"]["status"] == "no_repository"
    if shutil.which("git"):
        with tempfile.TemporaryDirectory() as folder:
            subprocess.run(["git", "init", "-q", "-b", "feature/demo", folder], check=True)
            pid = app.call("add_project", path=folder)["id"]
            assert refresh(app, pid) == {"status": "branch", "branch": "feature/demo"}
            def git(*args):
                return subprocess.check_output(["git","-C",folder,"-c","user.name=Test","-c","user.email=test@example.invalid","-c","commit.gpgsign=false","-c","core.hooksPath=.no-hooks",*args],text=True).strip()
            git("commit","--allow-empty","-qm","base")
            git("branch","release")
            git("update-ref","refs/remotes/origin/release","HEAD")
            git("update-ref","refs/remotes/origin/new","HEAD")
            app.call("open_project_branches",id=pid)
            for _ in range(120):
                state=app.call("project_branches")
                if not state["loading"]:
                    break
                time.sleep(.05)
            assert state["total"]==4 and state["head"]=="feature/demo",state
            assert state["status"]["modified"]==0 and state["status"]["staged"]==0
            assert not state["fetching"] and state["fetch_ok"] is None
            assert state["selected"] is None
            for ref in ["refs/heads/feature/demo","refs/remotes/origin/release","refs/heads/missing"]:
                try:
                    app.call("select_project_branch",reference=ref)
                except RuntimeError:
                    pass
                else:
                    raise AssertionError("invalid ref selected")
            assert app.call("filter_project_branches",text="RELEASE")["total"]==2
            app.call("filter_project_branches",text="")
            ref="refs/remotes/origin/new"
            assert app.call("select_project_branch",reference=ref)["selected"]==ref
            print("branch-picker",app.call("screenshot"))
            assert not app.call("close_project_branches")["open"]
            assert git("branch","--show-current")=="feature/demo"
            for i in range(7):
                git("branch",f"topic/{i}")
            app.call("open_project_branches",id=pid)
            for _ in range(120):
                state=app.call("project_branches")
                if not state["loading"]:
                    break
                time.sleep(.05)
            assert state["pages"]==2
            assert app.call("project_branch_page",page=2)["offset"]==6
            try:
                app.call("project_branch_page",page=3)
            except RuntimeError:
                pass
            else:
                raise AssertionError("invalid branch page")
            app.call("close_project_branches")
            app.call("search", text="FEATURE/DEMO")
            match, = app.call("list_visible")
            assert match["id"] == pid
            subprocess.run(["git", "-C", folder, "symbolic-ref", "HEAD", "refs/heads/main"], check=True)
            assert refresh(app, pid)["branch"] == "main"
            assert app.call("list_visible") == []
            # Simulate a detached HEAD without relying on a configured Git identity.
            (Path(folder) / ".git" / "HEAD").write_text("a" * 40 + "\n", encoding="ascii")
            assert refresh(app, pid) == {"status": "detached", "branch": None}
            app.call("unlink_project", id=pid)
            try:
                app.call("refresh_project_branch", id=pid)
            except RuntimeError as exc:
                assert "项目不存在" in str(exc)
            else:
                raise AssertionError("Unlinked project still accepted")
    try:
        app.call("open_project_tree", id=-1)
        raise AssertionError("unknown project")
    except RuntimeError:
        pass
    second=next(p for p in app.call("list_projects") if p["id"]!=item["id"])
    check_browser(app, item["id"], second["id"])
    app.call("group_project",id=second["id"],machine="办公机",workspace="演示")
    assert app.call("open_workspace",name="演示")["tree"]["roots"]==2
    try:
        app.call("open_workspace",name="")
        raise AssertionError("empty workspace")
    except RuntimeError:
        pass
    app.call("open_project_tree", id=item["id"])
    for _ in range(100):
        tree=app.call("editor_state")["tree"]
        if not tree["loading"]:
            break
        time.sleep(0.05)
    assert tree["visible"] and tree["rows"] >= 3
    try:
        app.call("reload_editor")
    except RuntimeError:
        pass
    else:
        raise AssertionError("reload without document succeeded")
    original, = tree["items"]
    assert original["expanded"]
    def wait_tree():
        for _ in range(150):
            state = app.call("editor_state")["tree"]
            if not state["loading"]:
                return state
            time.sleep(0.04)
        raise AssertionError("workspace refresh timed out")

    for _ in range(2):
        app.call("add_editor_project", id=second["id"])
        both = wait_tree()
        assert both["roots"] == 2 and both["items"][0] == original
        assert all(r["expanded"] for r in both["items"])
    assert "path" not in str(both) and "protocol" not in str(both)
    app.call("refresh_editor_tree")
    assert wait_tree() == both
    print("editor-tree", app.call("screenshot"))
    removed = both["items"][1]["id"]
    app.call("refresh_editor_tree")
    app.call("remove_editor_root", id=removed)
    assert wait_tree() == tree
    for op, target in [("remove_editor_root",removed),("add_editor_project",-1)]:
        try:
            app.call(op, id=target)
        except RuntimeError:
            pass
        else:
            raise AssertionError("stale project or root accepted")
    app.call("remove_editor_root",id=original["id"])
    assert not wait_tree()["visible"]
    try:
        app.call("refresh_editor_tree")
    except RuntimeError:
        pass
    else:
        raise AssertionError("empty workspace refresh succeeded")
    app.call("open_project_tree",id=item["id"])
    assert wait_tree()["items"][0]["id"] != original["id"]
    print(app.call("screenshot"))
    app.call("navigate", page="workbench")
    app.call("search", text="no matching project")
    assert app.call("list_visible") == []
    app.call("navigate", page="calculator")
    assert app.call("calculator_history") == history

    def memory(action):
        return app.call("calculator_memory", action=action)["memory"]

    def reject_calculation(op, **fields):
        try:
            app.call(op, **fields)
        except RuntimeError:
            return
        raise AssertionError((op, fields))

    assert memory("read") is None
    reject_calculation("calculator_memory", action="recall")
    reject_calculation("recall_calculation", index=8, expression=True)
    assert app.call("recall_calculation", index=0, expression=True)["value"] == "(125+75)×15%"
    assert app.call("calculator_state") == dict(last="30", preview="30", showing_result=False)
    reject_calculation("insert_last_result")
    assert memory("store") == "30"
    assert app.call("recall_calculation", index=1, expression=False)["value"] == "80"
    assert memory("add") == "110"
    assert memory("subtract") == "30"
    assert memory("recall") == "30"
    for expression in ("inv(0)", "sqrt(-1)", "sq(1e200)", "abs()", "0^0", "(-2)^0.5", "2^"):
        reject_calculation("calculate", expression=expression)
    assert memory("read") == "30"
    assert app.call("calculator_history") == history
    assert app.call("calculate", expression="sqrt(sq(3)+sq(4))")["result"] == "5"
    assert app.call("calculate", expression="abs(-2)+inv(4)")["result"] == "2.25"
    assert app.call("calculator_state") == dict(last="2.25", preview="2.25", showing_result=True)
    before = app.call("calculator_history")
    assert app.call("insert_last_result") == dict(last="2.25", preview="2.25", showing_result=False)
    app.call("recall_calculation", index=1, expression=True)
    assert app.call("calculator_state") == dict(last="2.25", preview="5", showing_result=False)
    assert app.call("calculator_history") == before
    print("calculator-memory", app.call("screenshot"))
    app.call("navigate", page="tools")
    reject_calculation("calculator_state")
    reject_calculation("insert_last_result")
    reject_calculation("calculator_memory", action="clear")
    reject_calculation("recall_calculation", index=0, expression=True)
    app.call("navigate", page="calculator")
    assert memory("read") == "30"
    assert memory("clear") is None
    assert app.call("calculate", expression="2^3^2")["result"] == "512"
    assert app.call("recall_calculation", index=0, expression=True)["value"] == "2^3^2"
    assert app.call("calculator_state")["preview"] == "512"
    assert memory("store") == "512"
    assert memory("clear") is None
    assert app.call("calculate", expression="1e308")["result"] == "1e308"
    assert memory("store") == "1e308"
    reject_calculation("calculator_memory", action="add")
    assert memory("read") == "1e308"

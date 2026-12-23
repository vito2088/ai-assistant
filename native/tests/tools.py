"""Exercise the native tools and project search without launching another app."""
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from assistant import Assistant

with Assistant() as app:
    nav = app.call("navigation")
    for group in nav["groups"]:
        for item in group["pages"]:
            app.call("navigate", page=item["page"])
            assert app.call("navigation")["active"] == group["id"]
    app.call("navigate", page="tools")
    assert [item["label"] for item in app.call("list_visible")] == [
        "截图", "录屏", "计算器", "提醒", "取色", "一键灭屏", "绘画", "磁盘管理", "系统应用"]
    app.call("search", text="计算器")
    assert app.call("list_visible") == [{"label": "计算器", "legacy": False, "page": "calculator"}]
    app.call("search", text="")
    print(app.call("screenshot"))
    app.call("navigate", page="calculator")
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
    app.call("search", text="no matching project")
    assert app.call("list_visible") == []
    app.call("navigate", page="calculator")
    assert app.call("calculator_history") == history

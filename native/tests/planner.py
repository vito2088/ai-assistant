"""Exercise the planner in an isolated GPUI window."""
from datetime import date, timedelta
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from assistant import Assistant


def rejected(app, op, **fields):
    try:
        app.call(op, **fields)
    except RuntimeError:
        return
    raise AssertionError(f"{op} unexpectedly succeeded")


def planner():
    today = date.today()
    with Assistant() as app:
        schema = str(app.call("describe")["schema"])
        assert all(op in schema for op in ("plan_todo", "select_day", "list_visible"))
        for task, offset, star, done in [
            ("整理项目周报，补充本周数据", 0, True, False),
            ("确认下次评审的时间", -1, False, False),
            ("检查新标签页和书签布局", 0, False, False),
            ("整理会议纪要", 1, False, False),
            ("复核交互原型", 0, False, True),
        ]:
            due = (today + timedelta(days=offset)).isoformat()
            item = app.call("save_todo", text=task, due=due, starred=star)
            if done:
                app.call("set_done", id=item["id"], done=True)
        print(app.call("screenshot"))
        app.call("navigate", page="overdue")
        assert len(app.call("list_visible")) == 1
        app.call("navigate", page="starred")
        star, = app.call("list_visible")
        assert star["starred"]
        app.call("select_day", date=today.isoformat())
        assert app.call("state")["agenda_date"] == today.isoformat()
        assert len(app.call("list_visible")) == 3
        print(app.call("screenshot"))
        app.call("search", text="周报")
        assert app.call("list_visible") == [star]
        rejected(app, "select_day", date="2027-02-29")
        rejected(app, "plan_todo", id=star["id"], due="bad", starred=False)
        assert app.call("list_visible") == [star]
        app.call("plan_todo", id=star["id"], due="", starred=False)
        assert not app.call("list_visible")
        nav = app.call("navigation")
        assert nav["active"] == "document"
        assert [g["id"] for g in nav["groups"]] == [
            "ai", "codex", "document", "workbench", "terminal", "files",
            "browser", "editor", "tools", "settings"]
        app.call("navigate", page="workbench")
        root = Path(__file__).resolve().parents[1]
        task = app.call("add_project", path=str(root))
        rejected(app, "add_project", path=str(root))
        rejected(app, "add_project", path=str(root / "Cargo.toml"))
        rejected(app, "request_delete", id=star["id"])
        app.call("favorite_project", id=task["id"], favorite=True)
        assert app.call("list_projects")[0]["favorite"]
        print(app.call("screenshot"))
        app.call("unlink_project", id=task["id"])
        assert app.call("list_projects") == [] and root.is_dir()
        app.call("navigate", page="browser")
        app.call("set_sidebar", collapsed=True)
        assert app.call("state")["sidebar_collapsed"]
        rejected(app, "list_visible")
        print(app.call("screenshot"))


if __name__ == "__main__":
    planner()

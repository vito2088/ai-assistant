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
        rejected(app, "agenda_week")
        assert "plan_todos" in schema
        assert "preview_entry" in schema
        rejected(app, "close_entry_preview")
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
        rejected(app, "preview_entry", id=-1)
        assert app.call("preview_entry", id=star["id"]) == {"open": True, "id": star["id"]}
        assert not app.call("close_entry_preview")["open"]
        assert star["starred"]
        app.call("select_day", date=today.isoformat())
        assert app.call("state")["agenda_date"] == today.isoformat()
        assert len(app.call("list_visible")) == 3
        print(app.call("screenshot"))
        week = app.call("agenda_week")
        assert len(week) == 7
        assert week[today.weekday()] == {"date": today.isoformat(), "pending": 2, "done": 1}
        app.call("search", text="周报")
        assert app.call("agenda_week") == week
        assert app.call("list_visible") == [star]
        rejected(app, "select_day", date="2027-02-29")
        rejected(app, "plan_todo", id=star["id"], due="bad", starred=False)
        assert app.call("list_visible") == [star]
        app.call("plan_todo", id=star["id"], due="", starred=False)
        assert not app.call("list_visible")
        assert app.call("agenda_week")[today.weekday()]["pending"] == 1
        app.call("select_day", date="2026-12-31")
        app.call("plan_todo", id=star["id"], due="2027-01-01")
        cross_year = app.call("agenda_week")
        assert cross_year[0]["date"] == "2026-12-28"
        assert cross_year[-1]["date"] == "2027-01-03"
        assert cross_year[4]["pending"] >= 1
        app.call("plan_todo", id=star["id"], due="")
        nav = app.call("navigation")
        assert nav["active"] == "document"
        assert [g["id"] for g in nav["groups"]] == [
            "assistant", "files", "workbench", "document", "browser", "terminal",
            "editor", "ai", "tools", "home", "settings"]
        app.call("navigate", page="all")
        child = app.call("add_subtask", parent=star["id"], text="复核 #工作")
        leaf = app.call("add_subtask", parent=child["id"], text="汇总 #工作组")
        rejected(app, "add_subtask", parent=leaf["id"], text="超过层级")
        app.call("search", text="#工作")
        row, = app.call("list_visible")
        assert row["parent"] == star["id"] and row["depth"] == 1 and row["tags"] == ["#工作"]
        app.call("organize_entry", id=child["id"],category="研发", labels=["项目","计划"])
        app.call("search",text="@研发")
        assert app.call("list_visible")[0]["tags"] == ["#工作","#项目","#计划"]
        rejected(app,"organize_entry",id=child["id"],category="x"*33,labels=[])
        rejected(app,"regroup_entries",ids=[child["id"],-1],category="丢弃")
        assert len(app.call("list_visible"))==1
        app.call("regroup_entries",ids=[child["id"],leaf["id"]],category="合并")
        app.call("search",text="@合并")
        assert len(app.call("list_visible"))==2
        assert all(x["image_count"]==0 for x in app.call("list_visible"))
        ids = [child["id"], leaf["id"]]
        rejected(app, "plan_todos", ids=ids + [-1], due="2027-01-01")
        rejected(app, "plan_todos", ids=ids, due="2027-02-29")
        assert all(item["due"] is None for item in app.call("list_visible"))
        app.call("plan_todos", ids=ids, due="2028-02-29")
        assert all(item["due"] == "2028-02-29" for item in app.call("list_visible"))
        app.call("navigate", page="notes")
        body = "## 会议记录\n\n- **重点**\n- `代码`\n\n> 备注"
        app.call("save_note", text=body)
        note, = app.call("list_visible")
        app.call("preview_entry", id=note["id"])
        assert app.call("entry_preview_state") == {"open": True, "id": note["id"]}
        print(app.call("screenshot"))
        rejected(app, "plan_todos", ids=ids, due="")
        app.call("navigate", page="all")
        assert not app.call("entry_preview_state")["open"]
        app.call("plan_todos", ids=ids, due="")
        rejected(app,"move_entry",id=child["id"],before=leaf["id"])
        app.call("move_entry",id=star["id"])
        app.call("set_compact", compact=True)
        assert app.call("state")["compact"]
        app.call("configure_group", group="terminal", position=0, visible=False)
        first = app.call("navigation")["groups"][0]
        assert first["id"] == "terminal" and not first["visible"]
        rejected(app, "configure_group", group="settings", visible=False)
        rejected(app, "configure_group", group="ai", position=10)
        app.call("navigate", page="data")
        print(app.call("screenshot"))
        app.call("configure_group", group="terminal", visible=True)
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


def scheduling():
    with Assistant() as app:
        tomorrow = date.today() + timedelta(days=1)
        assert app.call("suggest_todo_date", text="明天出发")["due"] == tomorrow.isoformat()
        assert app.call("suggest_todo_date", text="2026-02-30")["due"] is None
        task = app.call("save_todo", text="复核", starred=True)["id"]
        rejected(app, "undo_todo_toggle", id=task)
        app.call("set_done", id=task, done=True)
        assert app.call("state")["undo_toggle_id"] == task
        rejected(app, "undo_todo_toggle", id=task + 1)
        app.call("undo_todo_toggle", id=task)
        row = app.call("list_todos")[0]
        assert not row["done"] and row["starred"]
        rejected(app, "undo_todo_toggle", id=task)


if __name__ == "__main__":
    scheduling()
    planner()

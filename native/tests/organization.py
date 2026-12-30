"""Exercise assigned tags, subtree moves and grouped timelines with a temporary store."""
from planner import Assistant, rejected


with Assistant() as app:
    app.call("navigate", page="all")
    a = app.call("save_todo", text="交接 #备注", due="2028-02-28")["id"]
    b = app.call("save_todo", text="夜班", due="2028-03-01")["id"]
    c = app.call("add_subtask", parent=a, text="配钥匙", due="2028-03-20")["id"]
    d = app.call("add_subtask", parent=c, text="领取钥匙")["id"]
    app.call("save_tag", name="首班", color="#408062")
    rejected(app, "save_tag", name="首班", color="#636363")
    rejected(app, "save_tag", name="多 词", color="#225588")
    rejected(app, "save_tag", name="错色", color="11AA00")
    app.call("organize_entry", id=a, category="工作", labels=["首班", "首班交接"])
    tags = app.call("list_tags")["tags"]
    assert tags["首班"] == "#408062" and "首班交接" in tags
    app.call("filter_tag", name="首班")
    assert [entry["id"] for entry in app.call("list_visible")] == [a]
    renamed = app.call("save_tag", previous="首班", name="早班", color="#2345FE")
    assert renamed["filter"] == "早班" and renamed["tags"]["早班"] == "#2345fe"
    assert app.call("list_visible")[0]["labels"] == "#早班 #首班交接"
    app.call("search", text="夜班")
    assert not app.call("list_visible")
    app.call("search", text="")
    app.call("filter_tag", name="")
    assert {e["id"] for e in app.call("list_visible")} == {b, c, d}
    app.call("filter_tag")
    rejected(app, "filter_tag", name="未知")
    rejected(app, "reparent_todo", id=a, parent=b)
    rejected(app, "reparent_todo", id=c, parent=d)
    rejected(app, "reparent_todo", id=c, parent=b, before=a)
    timeline = app.call("set_todo_timeline", period="month")
    assert timeline["groups"] == [
        {"label": "2028-03", "ids": [b]},
        {"label": "2028-02", "ids": [a, c, d]},
    ]
    assert [e["id"] for e in app.call("list_visible")] == [b, a, c, d]
    assert len(app.call("set_todo_timeline", period="week")["groups"]) == 1
    app.call("set_todo_timeline", period="day")
    app.call("reparent_todo", id=c, parent=b)
    assert app.call("todo_timeline")["groups"][0]["ids"] == [b, c, d]
    print("timeline", app.call("screenshot")["path"])
    app.call("set_todo_timeline", period="none")
    app.call("reparent_todo", id=c, before=a)
    assert next(x["depth"] for x in app.call("list_todos") if x["id"] == d) == 1
    app.call("navigate", page="notes")
    rejected(app, "reparent_todo", id=c)
    rejected(app, "todo_timeline")
    assert not app.call("list_tags")["tags"]
    app.call("save_tag", name="早班", color="#abcd12")
    app.call("navigate", page="all")
    app.call("delete_tag", name="早班")
    rejected(app, "delete_tag", name="早班")
    task = next(x for x in app.call("list_todos") if x["id"] == a)
    assert task["labels"] == "#首班交接" and task["text"] == "交接 #备注"

    # Preparing a task never writes a task or replaces another pending draft.
    before = app.call("list_todos")
    app.call("save_note", text="整理周报")
    note = app.call("list_notes")[0]["id"]
    rejected(app, "prepare_todo_from_note", id=note)
    app.call("navigate", page="notes")
    app.call("search", text="不存在的笔记")
    rejected(app, "prepare_todo_from_note", id=note)
    app.call("search", text="")
    result = app.call("prepare_todo_from_note", id=note)
    assert result["page"] == "all" and result["has_draft"]
    assert app.call("state")["has_todo_draft"]
    assert app.call("list_todos") == before
    assert app.call("list_notes")[0]["text"] == "整理周报"
    app.call("navigate", page="notes")
    rejected(app, "prepare_todo_from_note", id=note)

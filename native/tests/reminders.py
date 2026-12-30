"""Exercise the reminder UI and countdown transitions in a temporary instance."""
from datetime import date as day, timedelta
from pathlib import Path
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from assistant import Assistant


def rejected(app, reminder_id, paused):
    try:
        app.call("set_reminder_paused", id=reminder_id, paused=paused)
    except RuntimeError:
        return
    raise AssertionError("Invalid countdown transition accepted")


with Assistant() as app:
    app.call("navigate", page="reminders")
    def invalid(op, **fields):
        try:
            app.call(op, **fields)
        except RuntimeError:
            return
        raise AssertionError(f"Unexpected success for {op}")

    first = app.call("add_reminder", text="整理项目排期", minutes=3)["id"]
    second = app.call("add_reminder", text="确认下周计划", minutes=10)["id"]
    rejected(app, first, False)
    rejected(app, -1, True)
    running, frozen = app.call("set_reminder_paused", id=first, paused=True)
    assert running["id"] == second and not running["paused"]
    assert frozen["id"] == first and frozen["paused"] and not frozen["due"]
    assert frozen["at"] is None and 0 < frozen["remaining_seconds"] <= 180
    rejected(app, first, True)
    for reminder_id in (first, second, -1):
        try:
            app.call("snooze_reminder", id=reminder_id)
        except RuntimeError as exc:
            assert "只能延后已到期的提醒" in str(exc)
        else:
            raise AssertionError("Snoozed a paused, pending or absent reminder")
    print(app.call("screenshot")["path"])
    time.sleep(1.1)
    assert app.call("list_reminders")[1] == frozen
    before = int(time.time())
    resumed, other = app.call("set_reminder_paused", id=first, paused=False)
    assert other["at"] == running["at"]
    assert resumed["id"] == first and not resumed["paused"]
    assert before <= resumed["at"] - frozen["remaining_seconds"] <= int(time.time())
    rejected(app, first, False)

    assert resumed["kind"] == "countdown"
    for date, clock in [("2001-01-01", "09:30"), ("2099-02-29", "08:00"),
                        ("2099-02-28", "24:00"), ("2099-02-28", "9:00")]:
        try:
            app.call("add_reminder_at", text="invalid", date=date, time=clock)
        except RuntimeError:
            continue
        raise AssertionError("Invalid local date or time accepted")
    future = (day.today() + timedelta(days=7)).isoformat()
    item = app.call("add_reminder_at", text="项目评审", date=future, time="09:30")
    _, _, planned = app.call("list_reminders")
    invalid("set_countdowns_paused", ids=[planned["id"]], paused=True)
    assert app.call("copy_reminder_draft", id=planned["id"])["date"] == future
    invalid("set_reminder_preset", minutes=10)
    app.call("cancel_reminder_draft")
    assert planned["id"] == item["id"] and planned["kind"] == "scheduled"
    assert not planned["paused"] and not planned["due"]
    assert time.strftime("%Y-%m-%d %H:%M", time.localtime(planned["at"])) == f"{future} 09:30"
    rejected(app, planned["id"], True)
    scheduled = app.call("filter_reminders", filter="running", query="项目", kind="scheduled")
    assert scheduled["kind"] == "scheduled" and scheduled["ids"] == [planned["id"]]
    assert scheduled["counts"]["all"] == scheduled["counts"]["running"] == 1
    assert scheduled["pausable"] == scheduled["resumable"] == []
    assert len(app.call("list_reminders")) == 3
    invalid("filter_reminders", filter="all", query="", kind="unknown")
    invalid("filter_reminders", filter="all", query="a\nb", kind="countdown")
    assert app.call("reminder_view") == scheduled
    print("scheduled-filter", app.call("screenshot")["path"])
    countdown = app.call("filter_reminders", filter="all", query="项目", kind="countdown")
    assert countdown["ids"] == countdown["pausable"] == [first]
    empty = app.call("filter_reminders", filter="paused", query="", kind="scheduled")
    assert not empty["ids"] and empty["counts"]["running"] == 1
    reset = app.call("filter_reminders", filter="all", query="")
    assert reset["kind"] == "all" and reset["ids"] == [first, second, planned["id"]]

    def save(seconds=None, **fields):
        if seconds is not None:
            fields["schedule"] = {"kind": "countdown", "seconds": seconds}
        return app.call("save_reminder", text="交接", screen=False, **fields)["id"]

    invalid("save_reminder", text="未指定时间", screen=True)
    invalid("save_reminder", text="零秒", screen=True, schedule={"kind": "countdown", "seconds": 0})
    invalid("acknowledge_reminder", id=planned["id"])
    draft = app.call("open_reminder_draft", id=planned["id"])
    assert draft["date"] == future and draft["time"] == "09:30:00"
    invalid("open_reminder_draft")
    app.call("cancel_reminder_draft")
    assert app.call("list_reminders")[-1]["at"] == planned["at"]
    assert save(id=planned["id"]) == planned["id"]
    changed = app.call("list_reminders")[-1]
    assert changed["at"] == planned["at"] and not changed["screen"]
    assert save(120, id=planned["id"]) == planned["id"]
    app.call("set_reminder_paused", id=planned["id"], paused=True)
    save(30, id=planned["id"])
    paused = app.call("list_reminders")[-1]
    assert paused["paused"] and paused["remaining_seconds"] == 30
    assert len(app.call("delete_reminder", id=planned["id"])) == 2
    invalid("delete_reminder", id=planned["id"])
    invalid("set_reminder_preset", minutes=15)
    invalid("copy_reminder_draft", id=-1)
    invalid("filter_reminders", filter="all", query="a\nb")
    group = [app.call("add_reminder", text=f"Focus 专注 {m}", minutes=m)["id"] for m in (20, 40)]
    view = app.call("filter_reminders", filter="running", query="  FOCUS 专注 ")
    assert view["ids"] == view["pausable"] == group and view["searching"]
    assert view["counts"] == dict(all=2, running=2, paused=0, acknowledged=0, due=0)
    assert len(app.call("list_reminders")) == 4
    for ids in ([], group + [-1], group * 2):
        invalid("set_countdowns_paused", ids=ids, paused=True)
        assert app.call("reminder_view") == view
    app.call("set_countdowns_paused", ids=group, paused=True)
    assert app.call("reminder_view")["ids"] == []
    paused_view = app.call("filter_reminders", filter="paused", query="专注")
    assert paused_view["resumable"] == group
    print("paused-filter", app.call("screenshot")["path"])
    before = next(r for r in app.call("list_reminders") if r["id"] == group[0])
    rows = app.call("set_reminder_screen", id=group[0], screen=False)
    assert next(r for r in rows if r["id"] == group[0]) == dict(before, screen=False)
    app.call("open_reminder_draft", id=group[0])
    invalid("set_reminder_screen", id=group[0], screen=True)
    app.call("cancel_reminder_draft")
    draft = app.call("copy_reminder_draft", id=group[0])
    assert draft["has_text"] and draft["kind"] == "countdown"
    invalid("copy_reminder_draft", id=group[1])
    invalid("set_reminder_preset", minutes=7)
    for m in (5, 10, 15, 30, 60):
        assert app.call("set_reminder_preset", minutes=m) == {"seconds": m * 60}
    print("preset", app.call("screenshot")["path"])
    app.call("cancel_reminder_draft")
    assert len(app.call("list_reminders")) == 4
    app.call("set_countdowns_paused", ids=group, paused=False)
    assert app.call("reminder_view")["ids"] == []
    for i in group:
        app.call("delete_reminder", id=i)
    app.call("filter_reminders", filter="all", query="")
    due_group = [save(1) for _ in range(2)]
    hidden = app.call("save_reminder", text="独立提醒", screen=False,
                      schedule={"kind":"countdown","seconds":1})["id"]
    time.sleep(1.2)
    visible = app.call("filter_reminders", filter="due", query="交接")
    assert visible["due_ids"] == visible["ids"] == due_group
    print("batch-due",app.call("screenshot")["path"])
    for ids in ([], due_group*2, due_group+[hidden], [due_group[0]]*501):
        invalid("snooze_reminders", ids=ids, minutes=15)
        invalid("acknowledge_reminders", ids=ids)
    invalid("snooze_reminders", ids=due_group, minutes=7)
    app.call("open_reminder_draft")
    invalid("acknowledge_reminders", ids=due_group)
    app.call("cancel_reminder_draft")
    assert app.call("reminder_view") == visible
    rows = app.call("snooze_reminders", ids=due_group, minutes=15)
    assert [r["id"] for r in rows if r["due"]] == [hidden]
    assert len({r["at"] for r in rows if r["id"] in due_group}) == 1
    assert not app.call("reminder_view")["due_ids"]
    for i in due_group:
        save(1, id=i)
    time.sleep(1.2)
    rows = app.call("acknowledge_reminders", ids=due_group)
    assert {r["id"] for r in rows if r["acknowledged"]} == set(due_group)
    assert [r["id"] for r in rows if r["due"]] == [hidden]
    invalid("acknowledge_reminders", ids=due_group)
    for i in due_group+[hidden]:
        app.call("delete_reminder", id=i)
    app.call("filter_reminders", filter="all", query="")
    short = save(1)
    time.sleep(1.2)
    due = app.call("list_reminders")[0]
    assert due["id"] == short and due["due"] and not due["screen"]
    print("list-only", app.call("screenshot")["path"])
    done = app.call("acknowledge_reminder", id=short)[-1]
    assert done["acknowledged"] and not done["due"]
    invalid("set_reminder_screen", id=short, screen=True)
    assert app.call("filter_reminders", filter="acknowledged", query="")["ids"] == [short]
    assert app.call("copy_reminder_draft", id=short)["kind"] == "countdown"
    app.call("cancel_reminder_draft")
    app.call("filter_reminders", filter="all", query="")
    invalid("acknowledge_reminder", id=short)
    invalid("snooze_reminder", id=short)
    save(1, id=short)
    time.sleep(1.2)
    later = next(r for r in app.call("snooze_reminder", id=short) if r["id"] == short)
    assert 299 <= later["remaining_seconds"] <= 300
    assert not later["acknowledged"] and not later["due"]
    for minutes in (15, 30):
        save(1, id=short)
        time.sleep(1.2)
        before = next(r for r in app.call("list_reminders") if r["id"] == short)
        assert before["due"]
        for unsupported in (0, 10, 31):
            invalid("snooze_reminder", id=short, minutes=unsupported)
        assert next(r for r in app.call("list_reminders") if r["id"] == short)["at"] == before["at"]
        items = app.call("snooze_reminder", id=short, minutes=minutes)
        later = next(r for r in items if r["id"] == short)
        assert minutes * 60 - 1 <= later["remaining_seconds"] <= minutes * 60
        assert not later["due"] and not later["acknowledged"]
        invalid("snooze_reminder", id=short, minutes=minutes)


def reject_draft(app, task_id):
    try:
        app.call("prepare_todo_reminder", id=task_id)
    except RuntimeError:
        return
    raise AssertionError("Unexpected reminder draft")


with Assistant() as app:
    app.call("navigate", page="all")
    item = app.call("save_todo", text="确认早班交接", due="2099-06-12")
    try:
        app.call("save_todo", text="长" * 201)
    except RuntimeError:
        pass
    else:
        raise AssertionError("Too-long task accepted")
    reject_draft(app, -1)
    app.call("navigate", page="notes")
    reject_draft(app, item["id"])
    app.call("navigate", page="all")
    draft = app.call("prepare_todo_reminder", id=item["id"])
    assert draft == dict(kind="scheduled", date="2099-06-12", time="09:00", has_text=True)
    assert app.call("state")["reminder_draft"] == draft
    assert app.call("list_reminders") == []
    print("scheduled-draft", app.call("screenshot")["path"])
    app.call("navigate", page="all")
    another = app.call("save_todo", text="晚班", due="2099-06-15")
    reject_draft(app, another["id"])
    assert app.call("state")["page"] == "all"
    app.call("navigate", page="reminders")
    assert app.call("state")["reminder_draft"] == draft
    assert app.call("list_reminders") == []

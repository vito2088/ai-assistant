"""Live GPUI thread switching with an isolated, loopback-only model fixture."""
import json
import os
from pathlib import Path
import sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from threading import Event, Thread
from time import monotonic, sleep

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from assistant import Assistant

review, release, slow, late, returned = (Event() for _ in range(5))
requests = []


class Model(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        requests.append(body)
        prompt = body["messages"][-1]["content"]
        answer = "把会话按项目归类，列表显示每轮任务的负责人和进度。"
        if prompt == "暂停测试":
            slow.set()
            late.wait(12)
        if body["model"] == "QA-v1":
            self.send_error(503)
            return
        if prompt == "模拟失败":
            self.send_error(503)
            return
        if body["model"] == "Reviewer":
            review.set()
            release.wait(12)
            answer = "建议补充一个进行中筛选，便于在多个项目之间追踪任务。"
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.end_headers()
        self.wfile.write(json.dumps({"choices": [{"message": {"content": answer}}]}).encode())
        if prompt == "暂停测试":
            returned.set()


def check(app):
    def run(op, **kw):
        return app.call("collaboration", action=dict(op=op, **kw))

    def reject(op, **kw):
        try:
            run(op, **kw)
        except RuntimeError:
            return
        raise AssertionError(op)

    def wait(thread, phase):
        end = monotonic() + 8
        while monotonic() < end:
            row = next(t for t in run("threads")["threads"] if t["id"] == thread)
            if row["phase"] == phase:
                return row
            sleep(.05)
        raise AssertionError(row)

    assert "collaboration" in str(app.call("describe"))
    reject("threads")
    project = app.call("add_project", path=str(Path(__file__).resolve().parents[1]))["id"]
    app.call("navigate", page="ai")
    reject("create", project=-1)
    reject("select", id=-1)
    reject("previous")
    a = run("create", project=project, title="协作面板改版")["id"]
    reject("start", id=a)
    run("draft", id=a, text="列出会话面板的改进方案。", review=True)
    run("start", id=a)
    b = run("create", title="发布说明")["id"]
    run("draft", id=b, text="独立草稿", review=False)
    assert review.wait(8)
    assert wait(a, "reviewing")["completed"] == 1
    assert run("threads")["selected"] == b
    assert "独立草稿" not in str(run("threads"))
    assert run("filter", text="native", active_only=True)["ids"] == [a]
    assert run("previous")["id"] == a
    assert run("read", id=a)["draft"] == ""
    print(app.call("screenshot"))
    run("select", id=b)
    assert run("read", id=b)["draft"] == "独立草稿"
    run("start", id=b)
    assert wait(b, "done")["steps"] == 1
    assert "改进方案" not in str(requests[-1])
    release.set()
    assert wait(a, "done")["completed"] == 2
    assert run("threads")["selected"] == b
    assert run("read", id=a)["turns"][0]["feedback"]
    run("draft", id=b, text="暂停测试", review=True)
    turn = run("start", id=b)["turn"]
    assert slow.wait(8)
    reject("stop", id=a, turn=turn)
    run("stop", id=b, turn=turn)
    late.set()
    assert returned.wait(8)
    run("draft", id=b, text="模拟失败", review=False)
    run("start", id=b)
    wait(b, "failed")
    assert run("read", id=b)["turns"][1]["phase"] == "stopped"
    assert len(requests) == 5
    app.call("navigate", page="ai_tasks")
    tasks = run("tasks")
    assert len(tasks) == 4 and "独立草稿" not in str(tasks)
    reject("focus", turn=-1)
    print(app.call("screenshot"))
    assert run("focus", turn=turn)["id"] == b
    assert app.call("state")["page"] == "ai"
    run("select", id=a)
    print(app.call("screenshot"))

    app.call("navigate", page="ai_members")
    reject("save_member", name=" ", model="", instructions="")
    writer = run("save_member", name="产品经理", model="Draft-v1", instructions="给出可验证的需求清单")["id"]
    reviewer = run("save_member", name="测试工程师", model="QA-v1", instructions="按风险排序")["id"]
    reject("save_member", name="产品经理", model="", instructions="")
    assert "按风险排序" not in str(run("members"))
    assert run("member", id=reviewer)["instructions"] == "按风险排序"
    reject("assign", id=a, writer=writer, reviewer=-1, review=True)
    run("assign", id=a, writer=writer, reviewer=reviewer, review=True)
    print(app.call("screenshot"))
    run("select", id=a)
    run("draft", id=a, text="制定下个版本的验收标准", review=True)
    first = run("start", id=a)["turn"]
    assert wait(a, "failed")["completed"] == 1
    assert requests[-2]["model"] == "Draft-v1"
    assert "给出可验证的需求清单" in requests[-2]["messages"][0]["content"]
    assert "按风险排序" not in str(requests[-2])
    assert "按风险排序" in requests[-1]["messages"][0]["content"]
    assert "给出可验证的需求清单" not in str(requests[-1])
    assert run("tasks")[0]["member"] == "测试工程师"
    assert run("filter_tasks", text="产品经理", status="failed")["ids"] == [first]
    assert run("filter_tasks", text="测试工程师", status="failed")["ids"] == [first]
    assert run("filter_tasks", text="native", status="stopped")["ids"] == []
    assert run("filter_tasks", text="发布说明", status="stopped")["ids"] == [turn]
    reject("filter_tasks", text="", status="unknown")
    print(app.call("screenshot"))
    run("save_member", id=reviewer, name="质量负责人", model="QA-v2", instructions="检查验收标准")
    run("draft", id=a, text="下一条待发任务", review=True)
    reject("retry", id=b, turn=first)
    reject("retry", id=a, turn=turn)
    count = len(requests)
    second = run("retry", id=a, turn=first)["turn"]
    assert wait(a, "done")["completed"] == 2
    assert len(requests) == count + 1
    assert requests[-1]["model"] == "QA-v2"
    assert "检查验收标准" in requests[-1]["messages"][0]["content"]
    assert "下一条待发任务" not in str(requests[-1])
    history = run("read", id=a)
    assert history["draft"] == "下一条待发任务"
    new, old = history["turns"][:2]
    assert new["retry_of"] == first and new["id"] == second
    assert new["answer"] == old["answer"] and new["writer_name"] == "产品经理"
    assert new["reviewer_name"] == "质量负责人"
    assert old["reviewer_name"] == "测试工程师"
    reject("retry", id=a, turn=second)
    app.call("navigate", page="ai_tasks")
    assert run("filter_tasks", text="质量负责人", status="done")["ids"] == [second]
    run("filter_tasks", text="", status="all")
    print(app.call("screenshot"))
    run("select", id=a)
    print(app.call("screenshot"))
    run("select", id=b)
    assert next(t for t in run("threads")["threads"] if t["id"] == b)["writer"] is None
    reject("create_room", members=[writer,writer])
    reject("create_room", members=[])
    private = run("create_room",members=[writer])["id"]
    reject("assign", id=private,writer=reviewer,review=False)
    reject("draft", id=private,text="test",review=True)
    run("draft", id=private,text="private",review=False)
    group=run("create_room",members=[writer,reviewer],title="评审组")["id"]
    reject("assign",id=group,writer=writer,reviewer=writer,review=True)
    run("assign",id=group,writer=reviewer,reviewer=writer,review=True)
    assert run("read", id=group)["draft"]==""
    assert set(next(t for t in run("threads")["threads"] if t["id"]==group)["history_members"])=={writer,reviewer}
    assert run("read", id=private)["draft"]=="private"
    reject("save_member",name="removed",model="cli:codex",instructions="")
    for kind in ("claude",):
        worker=run("save_member",name=kind,model="cli:"+kind,instructions="")["id"]
        cliroom=run("create_room",members=[worker])["id"]
        run("draft",id=cliroom,text="test",review=False)
        reject("start",id=cliroom)
        assert run("read",id=cliroom)["draft"]=="test"


with ThreadingHTTPServer(("127.0.0.1", 0), Model) as server:
    Thread(target=server.serve_forever, daemon=True).start()
    os.environ.update(ASSISTANT_AI_BASE_URL=f"http://127.0.0.1:{server.server_port}/v1",
                      ASSISTANT_AI_MODEL="Writer", ASSISTANT_AI_REVIEW_MODEL="Reviewer",
                      ASSISTANT_AI_KEY="")
    try:
        with Assistant() as app:
            check(app)
    finally:
        late.set()
        release.set()
        server.shutdown()

# Exercise the rejection boundary without sending traffic or using a real API token.
os.environ["ASSISTANT_AI_BASE_URL"] = "https://example.invalid/v1"
with Assistant() as app:
    app.call("navigate", page="ai")
    def call(op, **kw):
        return app.call("collaboration", action=dict(op=op, **kw))
    thread = call("create")["id"]
    call("draft", id=thread, text="仅供本地显示", review=False)
    try:
        call("start", id=thread)
    except RuntimeError as error:
        assert "远程模型" in str(error)
    else:
        raise AssertionError("Remote submission should require a human click")
    assert call("tasks") == []
    assert call("read", id=thread)["draft"] == "仅供本地显示"

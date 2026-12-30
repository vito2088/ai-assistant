"""Check local-only change details, row accounting and page boundaries."""
from pathlib import Path
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from assistant import Assistant


def reject(app, page):
    try:
        app.call("project_change_page", page=page)
    except RuntimeError:
        return
    raise AssertionError(f"Unexpectedly accepted page {page}")


def reject_diff(app, index):
    try:
        app.call("project_change_diff", index=index)
    except RuntimeError:
        return
    raise AssertionError(f"Unexpectedly accepted diff row {index}")


def reject_filter(app, text=""):
    try:
        app.call("filter_project_changes", text=text, kind="all")
    except RuntimeError:
        return
    raise AssertionError("Invalid filter accepted")


with tempfile.TemporaryDirectory() as root, Assistant() as app:
    subprocess.run(["git", "init", "-q", "-b", "main", root], check=True)
    for i in range(7):
        (Path(root) / f"private {i}.txt").write_text("confidential", encoding="utf8")
    subprocess.run(["git", "-C", root, "add", "private 0.txt"], check=True)
    (Path(root) / "private 0.txt").write_text("changed again", encoding="utf8")
    app.call("navigate", page="workbench")
    pid = app.call("add_project", path=root)["id"]
    reject(app, 1)
    app.call("open_project_branches", id=pid)
    for _ in range(120):
        state = app.call("project_branches")
        if not state["loading"]:
            break
        time.sleep(0.05)
    status = state["status"]
    assert status["staged"] == status["modified"] == 1, status
    assert status["change_count"] == 7 and status["change_pages"] == 2, status
    assert status["change_page"] == 0
    reject_diff(app, 1)
    reject_filter(app)
    for page in (1, 2, 0):
        state = app.call("project_change_page", page=page)
        assert "private " not in str(state) and "confidential" not in str(state)
        assert state["status"]["change_page"] == page
        if page == 1:
            print("git-changes", app.call("screenshot"))
            assert state["status"]["can_commit"] and state["status"]["can_stage_all"]
            before = (Path(root) / ".git/index").read_bytes()
            for action, extra in [("stage", {"index": 2}), ("unstage", {"index": 1}),
                                  ("stage_all", {}), ("commit", {})]:
                check = app.call("review_project_changes", action=action, **extra)
                assert check["status"]["review"] == action and not check["status"]["writing"]
                assert "private " not in str(check) and "confidential" not in str(check)
                if action == "commit":
                    print("git-review", app.call("screenshot"))
                assert app.call("review_project_changes", action="cancel")["status"]["review"] is None
            for action, extra in [("stage", {"index": 0}), ("unstage", {"index": 2}),
                                  ("commit", {"index": 1}), ("stage_all", {"index": 1})]:
                try:
                    app.call("review_project_changes", action=action, **extra)
                except RuntimeError:
                    continue
                raise AssertionError(action)
            assert before == (Path(root) / ".git/index").read_bytes()
            reject(app, 3)
            assert app.call("project_branches")["status"]["change_page"] == 1
            reject_diff(app, 7)
            reject_diff(app, 2)
            app.call("project_change_diff", index=1)
            for _ in range(120):
                state = app.call("project_branches")
                assert not any(secret in str(state) for secret in ("private ", "confidential", "changed again"))
                if not state["status"]["diff_loading"]:
                    break
                time.sleep(0.05)
            status = state["status"]
            assert status["diff_index"] == 1 and not status["diff_loading"]
            assert not status["diff_failed"] and not status["diff_truncated"]
            print("git-diff", app.call("screenshot"))
            assert app.call("project_change_diff", index=0)["status"]["diff_index"] == 0
            app.call("project_change_diff", index=1)
        elif page == 2:
            assert state["status"]["diff_index"] == 0
            reject_diff(app, 2)
            reject_filter(app, "x" * 513)
            for kind, query, count in [
                ("untracked", "PrIvAte 6", 1),
                ("untracked", "", 6),
                ("conflicts", "", 0),
                ("modified", "PRIVATE 0", 1),
                ("staged", "", 1),
                ("all", "missing-query", 0),
                ("all", "", 7),
            ]:
                filtered = app.call("filter_project_changes", text=query, kind=kind)
                assert not query or query.lower() not in str(filtered).lower()
                status = filtered["status"]
                assert status["change_count"] == 7 and status["change_matches"] == count
                assert status["change_page"] == 1 and status["change_kind"] == kind
                assert status["change_searching"] == bool(query)
                assert status["change_pages"] == (2 if count == 7 else 1)
                if count < 7:
                    reject(app, 2)
                if count == 0 or kind == "untracked":
                    reject_diff(app, 1)
                if kind == "modified":
                    assert app.call("project_change_diff", index=1)["status"]["diff_index"] == 1
                    # Let the last Git reader release the temporary repository on Windows.
                    for _ in range(120):
                        result = app.call("project_branches")["status"]
                        if not result["diff_loading"]:
                            break
                        time.sleep(0.05)
                    assert result["diff_index"] == 1 and not result["diff_loading"]
                    assert not result["diff_failed"]
            assert app.call("project_branches")["status"]["diff_index"] == 0
    app.call("close_project_branches")
    reject(app, 1)

use super::{Kind, Page, Store, Workspace};
use gpui_kit::{
    AppContext, Bounds, Keystroke, WindowBounds, WindowOptions, assets, component, px, size,
};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

#[test]
#[ignore = "Requires a Windows desktop"]
fn real_cmd_window() {
    let repo = tempfile::tempdir().unwrap();
    for args in [
        vec!["init", "-q", "-b", "main"],
        vec!["commit", "-qm", "initial", "--allow-empty"],
        vec!["branch", "feature/demo"],
    ] {
        assert!(
            std::process::Command::new("git")
                .arg("-C")
                .arg(repo.path())
                .args([
                    "-c",
                    "user.name=Test",
                    "-c",
                    "user.email=test@example.invalid",
                    "-c",
                    "commit.gpgsign=false",
                    "-c",
                    "core.hooksPath=.no-hooks"
                ])
                .args(args)
                .status()
                .unwrap()
                .success()
        );
    }
    for file in ["README.md", "Cargo.toml", "terminal-check.txt"] {
        std::fs::write(repo.path().join(file), b"test").unwrap();
    }
    let dir = repo.path().to_owned();
    let completed = Arc::new(AtomicBool::new(false));
    let done = completed.clone();
    gpui_kit::application()
        .with_assets(assets::AllAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            let app = gpui_kit::open_window(
                WindowOptions {
                    focus: false,
                    window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                        None,
                        if std::env::var_os("TERMINAL_NARROW").is_some() {
                            size(px(760.), px(540.))
                        } else {
                            size(px(1020.), px(700.))
                        },
                        cx,
                    ))),
                    titlebar: Some(component::TitleBar::title_bar_options()),
                    ..component::TitleBar::window_options()
                },
                cx,
                |w, cx| cx.new(|cx| Workspace::new(Store::temporary().unwrap(), w, cx)),
            );
            cx.spawn(async move |cx| {
                let (handle, view) = app.await.unwrap();
                let mut stage = 0;
                let mut start = Instant::now();
                for _ in 0..1500 {
                    cx.background_executor()
                        .timer(Duration::from_millis(10))
                        .await;
                    handle
                        .update(cx, |_, w, cx| {
                            if stage == 8 || stage == 11 {
                                for key in ["l", "s", "enter"] {
                                    assert!(
                                        w.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx),
                                        "unhandled {key}"
                                    );
                                }
                                stage += 1;
                                return;
                            }
                            if stage == 5 {
                                assert!(
                                    w.dispatch_keystroke(Keystroke::parse("enter").unwrap(), cx)
                                );
                                stage = 2;
                                return;
                            }
                            view.update(cx, |this, cx| {
                                if stage == 0 {
                                    this.navigate(Page::Terminal, w, cx);
                                    this.terminals.folder = Some(dir.clone());
                                    start = Instant::now();
                                    this.start_shell(Kind::Cmd, w, cx);
                                    stage = 1;
                                    return;
                                }
                                let t = this.terminals.tabs.last().unwrap();
                                let text = t.screen.screen().contents().to_lowercase();
                                if stage == 1 && text.contains('>') {
                                    eprintln!("GPUI CMD prompt {:?}", start.elapsed());
                                    assert!(t.direct.is_focused(w));
                                    stage = 8;
                                } else if stage == 9 && text.contains("terminal-check.txt") {
                                    eprintln!("CMD ls OK");
                                    assert!(this.send_key(
                                        t.id,
                                        b"echo roundtrip-%OS%".to_vec(),
                                        cx
                                    ));
                                    stage = 5;
                                } else if stage == 2 && text.contains("roundtrip-windows_nt") {
                                    eprintln!("GPUI CMD output {:?}", start.elapsed());
                                    assert!(this.send_key(t.id, b"git switch fea".to_vec(), cx));
                                    stage = 6;
                                } else if stage == 6 && text.contains("git switch fea") {
                                    assert!(this.send_key(t.id, vec![9], cx));
                                    stage = 7;
                                } else if stage == 7 && text.contains("git switch feature/demo") {
                                    assert!(this.send_key(t.id, vec![13], cx));
                                    stage = 13;
                                } else if stage == 13
                                    && t.repository.summary.as_ref().is_some_and(|g| {
                                        g.branch == "feature/demo" && g.untracked == 3
                                    })
                                {
                                    eprintln!("CMD switch and Git status OK");
                                    assert!(
                                        this.terminals
                                            .recall
                                            .rows(Kind::Cmd)
                                            .iter()
                                            .any(|s| s == "git switch feature/demo")
                                    );
                                    this.navigate(Page::All, w, cx);
                                    stage = 3;
                                } else if stage == 3 {
                                    let id = this.terminals.tabs[0].id;
                                    this.dispatch(super::Command::SelectTerminal { id }, w, cx)
                                        .unwrap();
                                    assert_eq!(this.page, Page::Terminal);
                                    assert!(this.terminals.tabs[0].direct.is_focused(w));
                                    assert_eq!(this.terminals.tabs.len(), 1);
                                    assert!(this.terminals.tabs[0].end.is_none());
                                    this.start_shell(Kind::PowerShell, w, cx);
                                    stage = 10;
                                } else if stage == 10 && text.contains(">") {
                                    assert!(t.direct.is_focused(w));
                                    stage = 11;
                                } else if stage == 12
                                    && text.contains("terminal-check.txt")
                                    && text.trim_end().ends_with('>')
                                    && super::completion::prompt(t.screen.screen()).is_some()
                                {
                                    eprintln!("PowerShell ls OK");
                                    assert!(
                                        this.terminals
                                            .recall
                                            .rows(Kind::PowerShell)
                                            .iter()
                                            .any(|s| s == "ls")
                                    );
                                    assert!(this.send_key(t.id, b"git status -sb\r".to_vec(), cx));
                                    stage = 14;
                                } else if stage == 14
                                    && text.contains("## feature/demo")
                                    && text.trim_end().ends_with('>')
                                {
                                    let persisted = super::recall::Recall::load(&this.store);
                                    assert!(
                                        persisted
                                            .rows(Kind::PowerShell)
                                            .iter()
                                            .any(|s| s == "git status -sb"),
                                        "submitted command missing from history"
                                    );
                                    this.terminals.recall = persisted;
                                    this.start_shell(Kind::PowerShell, w, cx);
                                    stage = 17;
                                } else if stage == 17
                                    && text.trim_end().ends_with('>')
                                    && t.repository.summary.is_some()
                                {
                                    let status = this.terminals.status().to_string();
                                    assert!(
                                        !status.contains("feature/demo")
                                            && !status.contains("git status")
                                    );
                                    assert!(this.send_key(t.id, b"git st".to_vec(), cx));
                                    stage = 15;
                                } else if stage == 15 && text.trim_end().ends_with("git st") {
                                    assert!(this.send_key(t.id, vec![9], cx));
                                    stage = 16;
                                } else if stage == 16
                                    && text.trim_end().ends_with("git status -sb")
                                    && t.repository
                                        .summary
                                        .as_ref()
                                        .is_some_and(|g| g.branch == "feature/demo")
                                {
                                    eprintln!("PowerShell history Tab OK");
                                    let id = t.id;
                                    this.refresh_terminal_git(id, cx).unwrap();
                                    this.toggle_history(id, cx);
                                    done.store(true, Ordering::SeqCst);
                                    stage = 4;
                                }
                            })
                        })
                        .unwrap();
                    if stage == 4 && std::env::var_os("ASSISTANT_TERMINAL_PREVIEW").is_some() {
                        let raw = handle
                            .update(cx, |_, w, _| crate::automation::test_window_handle(w))
                            .unwrap();
                        crate::automation::test_window_capture(raw, cx).await;
                    }
                    if stage == 4 {
                        break;
                    }
                }
                eprintln!("terminal test stage {stage}");
                cx.update(|cx| cx.quit());
            })
            .detach();
        });
    assert!(completed.load(Ordering::SeqCst));
}

use super::{Page, Plan, Snapshot, Store, Workspace, allowed, target};
use gpui_kit::{AppContext, WindowOptions, assets};
use std::time::Duration;

#[test]
fn urls_and_search() {
    assert_eq!(target("example.com", 0).unwrap(), "https://example.com/");
    assert_eq!(
        target("localhost:8080/x", 0).unwrap(),
        "http://localhost:8080/x"
    );
    assert!(
        target("查一下 Rust", 1)
            .unwrap()
            .starts_with("https://www.google.com/search?q=")
    );
    for s in [
        "javascript:alert(1)",
        "file:///C:/test",
        "https://u:p@example.com",
        "data:text/plain,hi",
    ] {
        assert!(!allowed(s));
        assert!(target(s, 0).is_err());
    }
}

#[test]
fn clipped_unicode_keeps_source() {
    let mut snapshot = Snapshot {
        title: "示例".into(),
        url: "https://example.org/".into(),
        text: "记录🌱".repeat(1000),
        links: vec![],
    };
    let (note, truncated) = snapshot.excerpt().unwrap();
    assert!(truncated && note.ends_with('…'));
    assert_eq!(note.chars().count(), 2000);
    assert!(note.contains(&snapshot.url));
    snapshot.url.push_str(&"a".repeat(2000));
    assert!(snapshot.excerpt().is_err());
}

#[test]
fn page_and_ai_inputs_are_constrained() {
    assert!(serde_json::from_str::<Plan>(r#"{"action":"up"}"#).is_ok());
    let data = r#"{"title":"demo","url":"https://example.org/","text":"test","links":[{"label":"one","url":"javascript:alert(1)"}]}"#;
    assert!(Snapshot::parse(data, "https://other.org/").is_err());
    assert!(
        Snapshot::parse(data, "https://example.org/")
            .unwrap()
            .links
            .is_empty()
    );
    for cmd in [
        r#"{"action":"script"}"#,
        r#"{"action":"open","url":"file:///x"}"#,
        r#"{"action":"up","script":"bad"}"#,
    ] {
        assert!(serde_json::from_str::<Plan>(cmd).is_err());
    }
}

#[gpui_kit::test]
fn browser_preferences(cx: &mut gpui_kit::TestAppContext) {
    use gpui_kit::{base::Root, px, size, test::TestWindowExt};
    cx.update(gpui_kit::init);
    let mut content = None;
    let handle = cx.open_window(size(px(900.), px(640.)), |w, cx| {
        let view = cx.new(|cx| Workspace::new(Store::temporary().unwrap(), w, cx));
        content = Some(view.clone());
        Root::new(view, w, cx)
    });
    let view = content.unwrap();
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("浏览器", cx);
        w.render_frame(cx);
        w.click("start-search", cx);
        w.input("file:///private", cx);
        w.click("前往", cx);
        assert!(view.read(cx).browser.tab().view.is_none());
        assert!(!view.read(cx).browser.status.is_empty());
        w.click("新建标签", cx);
        assert_eq!(view.read(cx).browser.tabs.len(), 2);
        w.click("定制浏览器", cx);
        w.click("左侧", cx);
        w.click("紧凑", cx);
        w.click("隐藏", cx);
        w.click("Google", cx);
        w.click("home-url", cx);
        w.input("example.org", cx);
        w.click("保存主页", cx);
        let raw = view.read(cx).store.preference("browser").unwrap().unwrap();
        let prefs: super::Prefs = serde_json::from_str(&raw).unwrap();
        assert!(prefs.vertical && prefs.compact && prefs.hide_bookmarks);
        assert_eq!(prefs.engine, 1);
        assert_eq!(prefs.home, "https://example.org/");
        w.click("事项与笔记", cx);
        w.click("笔记", cx);
        assert!(view.read(cx).page == Page::Notes);
    })
    .unwrap();
}

#[cfg(windows)]
#[test]
#[ignore = "Requires a Windows desktop and the loopback fixture in tests/webview.py"]
fn real_webview() {
    assert_eq!(
        std::env::var("ASSISTANT_AI_BASE_URL").unwrap(),
        "http://127.0.0.1:18827/v1"
    );
    assert!(
        std::env::var("ASSISTANT_AI_KEY")
            .unwrap_or_default()
            .is_empty()
    );
    let complete = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let done = complete.clone();
    gpui_kit::application()
        .with_assets(assets::AllAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            let open = gpui_kit::open_window(
                WindowOptions {
                    show: false,
                    focus: false,
                    ..Default::default()
                },
                cx,
                |w, cx| cx.new(|cx| Workspace::new(Store::temporary().unwrap(), w, cx)),
            );
            cx.spawn(async move |cx| {
                let (handle, view) = open.await.unwrap();
                let mut stage = 0;
                for _ in 0..150 {
                    cx.background_executor()
                        .timer(Duration::from_millis(150))
                        .await;
                    handle
                        .update(cx, |_, w, cx| {
                            view.update(cx, |this, cx| {
                                this.page = Page::Browser;
                                let b = &mut this.browser;
                                match stage {
                                    0 => {
                                        b.open("http://127.0.0.1:18827/".into(), w, cx);
                                        stage = 1;
                                    }
                                    1 if !b.tab().loading && b.tab().title == "Native Demo" => {
                                        b.capture();
                                        stage = 2;
                                    }
                                    2 if b.snapshot.is_some() => {
                                        let text = b.snapshot.as_ref().unwrap().display();
                                        assert!(text.contains("Browser demo"));
                                        assert!(
                                            !text.contains("secret-demo")
                                                && !text.contains("private-note")
                                        );
                                        b.prompt.update(cx, |s, cx| s.set_value("下一页", w, cx));
                                        b.ask(cx);
                                        stage = 3;
                                    }
                                    3 if matches!(b.plan, Some(Plan::Open { index: 1 })) => {
                                        assert_eq!(b.tab().url, "http://127.0.0.1:18827/");
                                        b.execute(w, cx);
                                        stage = 4;
                                    }
                                    4 if !b.tab().loading && b.tab().title == "Next page" => {
                                        b.add_tab(w, cx);
                                        assert!(b.tab().view.is_none());
                                        b.close(1, w, cx);
                                        assert!(b.tab().url.ends_with("/next"));
                                        b.open("http://127.0.0.1:18827/popup".into(), w, cx);
                                        stage = 5;
                                    }
                                    5 if b.tabs.len() == 2 => {
                                        assert!(b.tab().url.ends_with("/next"));
                                        stage = 6;
                                    }
                                    6 if !b.tab().loading && b.tab().title == "Next page" => {
                                        assert_eq!(b.tabs.len(), 2);
                                        b.close(1, w, cx);
                                        assert!(b.tab().url.ends_with("/popup"));
                                        b.close(0, w, cx);
                                        done.store(true, std::sync::atomic::Ordering::SeqCst);
                                        stage = 7;
                                    }
                                    _ => return,
                                }
                                eprintln!("stage {stage} {}", b.status);
                                cx.notify();
                            })
                        })
                        .unwrap();
                    if stage == 7 {
                        break;
                    }
                }
                cx.update(|cx| {
                    let b = &view.read(cx).browser;
                    eprintln!("stage {stage} {} {}", b.tab().title, b.status);
                    cx.quit();
                });
            })
            .detach();
        });
    assert!(complete.load(std::sync::atomic::Ordering::SeqCst));
}

//! Explicit, draft-only checks. Requests never include chat content or history.
use super::*;
use serde_json::{Value, json};
use std::time::{Duration, Instant};
use tokio::sync::oneshot;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    List,
    Test,
}

enum Response {
    Names(Vec<String>),
    Connected(u128),
}

#[derive(Default)]
pub(super) struct Check {
    pending: Option<(Mode, oneshot::Sender<()>)>,
    generation: u64,
    names: Vec<String>,
    page: usize,
    message: Option<String>,
    error: Option<String>,
}

impl Check {
    pub(super) fn invalidate(&mut self, clear_names: bool) {
        self.pending = None;
        self.generation = self.generation.wrapping_add(1);
        self.message = None;
        self.error = None;
        if clear_names {
            self.names.clear();
            self.page = 0;
        }
    }
}

fn ids(value: &Value, key: &str) -> Result<Vec<String>> {
    let rows = value["data"]
        .as_array()
        .context("该服务未返回兼容的模型列表，请手动填写模型 ID")?;
    let mut names = std::collections::BTreeSet::new();
    for row in rows {
        let Some(name) = row["id"].as_str().map(str::trim) else {
            continue;
        };
        if !name.is_empty()
            && name.len() <= 256
            && !name.chars().any(char::is_control)
            && (key.is_empty() || !name.contains(key))
        {
            names.insert(name.to_owned());
        }
    }
    ensure!(
        !names.is_empty(),
        "没有可选模型，请检查权限或手动填写模型 ID"
    );
    Ok(names.into_iter().collect())
}

fn network(error: reqwest::Error) -> anyhow::Error {
    if error.is_timeout() {
        anyhow::anyhow!("连接超时，请检查网络后重试")
    } else {
        anyhow::anyhow!("连接失败，请检查服务地址、证书或本机服务状态")
    }
}

async fn request(provider: Provider, mode: Mode, timeout: Duration) -> Result<Response> {
    let mut endpoint = provider.endpoint()?;
    if mode == Mode::List {
        endpoint = endpoint
            .join("../models")
            .map_err(|_| anyhow::anyhow!("服务地址无效"))?;
    }
    let mut client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(timeout)
        .redirect(reqwest::redirect::Policy::none());
    if matches!(
        endpoint.host_str(),
        Some("localhost" | "127.0.0.1" | "[::1]")
    ) {
        client = client.no_proxy();
    }
    let client = client
        .build()
        .map_err(|_| anyhow::anyhow!("无法初始化网络连接"))?;
    let mut req = if mode == Mode::List {
        client.get(endpoint)
    } else {
        let mut body = json!({"model":provider.model,"messages":[{"role":"user","content":"Reply OK only."}],"stream":false});
        if matches!(endpoint.host_str(), Some("open.bigmodel.cn" | "api.z.ai"))
            && ["glm-5", "glm-4.5", "glm-4.6", "glm-4.7"]
                .iter()
                .any(|prefix| provider.model.to_ascii_lowercase().starts_with(prefix))
        {
            body["thinking"] = json!({"type":"disabled"});
            body["max_tokens"] = json!(128);
        }
        client.post(endpoint).json(&body)
    };
    if !provider.key.is_empty() {
        req = req.bearer_auth(&provider.key);
    }
    let start = Instant::now();
    let mut res = req.send().await.map_err(network)?;
    match res.status().as_u16() {
        200..=299 => {}
        300..=399 => anyhow::bail!("服务要求重定向，已阻止转发。请核对基础地址"),
        401 | 403 => anyhow::bail!("认证失败，请检查 API 密钥和模型权限"),
        402 => anyhow::bail!("服务余额不足，请检查账户"),
        404 | 405 if mode == Mode::List => anyhow::bail!("服务没有模型列表接口，请手动填写模型 ID"),
        404 | 405 => anyhow::bail!("请检查服务的版本前缀和模型 ID"),
        400 | 422 => anyhow::bail!("请求参数不兼容，请核对模型 ID 与接口类型"),
        429 => anyhow::bail!("请求受限，请检查额度或稍后重试"),
        status => anyhow::bail!("服务返回 HTTP {status}，请稍后重试"),
    }
    let limit = if mode == Mode::List {
        4 * 1024 * 1024
    } else {
        256 * 1024
    };
    let mut raw = Vec::new();
    while let Some(chunk) = res.chunk().await.map_err(network)? {
        ensure!(
            raw.len() + chunk.len() <= limit,
            "响应过大，请手动填写模型 ID 或检查服务"
        );
        raw.extend_from_slice(&chunk);
    }
    let data: Value = serde_json::from_slice(&raw)
        .map_err(|_| anyhow::anyhow!("响应不是有效 JSON，请检查接口地址"))?;
    ensure!(
        data["error"].is_null(),
        "服务拒绝请求，请核对模型 ID、密钥或账号额度"
    );
    if mode == Mode::List {
        return Ok(Response::Names(ids(&data, &provider.key)?));
    }
    ensure!(
        data["choices"][0]["message"]["content"]
            .as_str()
            .is_some_and(|s| !s.trim().is_empty()),
        "未收到有效回复，请检查 Chat Completions 接口"
    );
    Ok(Response::Connected(start.elapsed().as_millis()))
}

fn execute(provider: Provider, mode: Mode, cancel: oneshot::Receiver<()>) -> Result<Response> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .context("无法启动连接检查")?;
    let timeout = Duration::from_secs(if mode == Mode::List { 25 } else { 45 });
    rt.block_on(async move {
        tokio::select! {
            biased;
            _=cancel=>anyhow::bail!("已取消"),
            result=request(provider,mode,timeout)=>result,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::{Mode, Provider, Response, execute, request};
    use std::{
        io::{BufRead, BufReader, Read, Write},
        net::TcpListener,
        thread,
        time::Duration,
    };

    fn sample(
        status: u16,
        body: &'static str,
        delay: Duration,
    ) -> (Provider, thread::JoinHandle<(String, String)>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let mut reader = BufReader::new(&mut stream);
            let mut headers = String::new();
            while !headers.ends_with("\r\n\r\n") {
                if reader.read_line(&mut headers).unwrap() == 0 {
                    break;
                }
            }
            let len = headers
                .lines()
                .find_map(|line| {
                    let (name, value) = line.split_once(':')?;
                    name.eq_ignore_ascii_case("content-length")
                        .then(|| value.trim().parse::<usize>().unwrap())
                })
                .unwrap_or(0);
            let mut payload = vec![0; len];
            reader.read_exact(&mut payload).unwrap();
            thread::sleep(delay);
            let _ = write!(
                stream,
                "HTTP/1.1 {status} Test\r\nLocation: http://{addr}/untrusted\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            (headers, String::from_utf8(payload).unwrap())
        });
        let provider = Provider {
            root: format!("http://{addr}/proxy/v1"),
            model: "local".into(),
            key: "dummy-token".into(),
        };
        (provider, handle)
    }

    #[test]
    fn fetch_deduplicates_ids_and_does_not_expose_an_echoed_key() {
        let (provider, handle) = sample(
            200,
            r#"{"data":[{"id":"z"},{"id":"dummy-token"},{"id":"a"},{"id":"z"},{"id":"bad\nid"}]}"#,
            Duration::ZERO,
        );
        let (_sender, cancel) = tokio::sync::oneshot::channel();
        let result = execute(provider, Mode::List, cancel).unwrap();
        let (headers, body) = handle.join().unwrap();
        assert!(headers.starts_with("GET /proxy/v1/models HTTP/1.1"));
        assert!(
            headers
                .to_lowercase()
                .contains("authorization: bearer dummy-token")
        );
        assert!(body.is_empty());
        let Response::Names(models) = result else {
            panic!("expected model IDs")
        };
        assert_eq!(models, ["a", "z"]);
    }

    #[test]
    fn test_only_sends_the_fixed_check_message() {
        let (mut provider, handle) = sample(
            200,
            r#"{"choices":[{"message":{"content":"OK"}}]}"#,
            Duration::ZERO,
        );
        provider.key.clear();
        let (_sender, cancel) = tokio::sync::oneshot::channel();
        let result = execute(provider, Mode::Test, cancel).unwrap();
        let (headers, body) = handle.join().unwrap();
        assert!(headers.starts_with("POST /proxy/v1/chat/completions HTTP/1.1"));
        assert!(!headers.to_lowercase().contains("authorization:"));
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&body).unwrap(),
            serde_json::json!({"model":"local","stream":false,"messages":[{"role":"user","content":"Reply OK only."}]})
        );
        assert!(matches!(result, Response::Connected(_)));
    }

    #[test]
    fn rejects_redirects_invalid_data_and_auth_without_reflecting_response() {
        for (status, match_text) in [
            (307, "重定向"),
            (401, "认证失败"),
            (429, "请求受限"),
            (200, "JSON"),
        ] {
            let (provider, handle) = sample(status, "dummy-token", Duration::ZERO);
            let (_sender, cancel) = tokio::sync::oneshot::channel();
            let err = execute(provider, Mode::List, cancel)
                .err()
                .unwrap()
                .to_string();
            handle.join().unwrap();
            assert!(err.contains(match_text));
            assert!(!err.contains("dummy-token") && !err.contains("http://"));
        }
    }

    #[test]
    fn local_timeout_is_recoverable() {
        let (provider, handle) = sample(200, "{}", Duration::from_millis(650));
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let err = rt
            .block_on(request(provider, Mode::List, Duration::from_millis(250)))
            .err()
            .unwrap()
            .to_string();
        handle.join().unwrap();
        assert!(err.contains("超时"));
    }

    #[test]
    fn cancelled_draft_does_not_start_a_request() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let provider = Provider {
            root: format!("http://{}/v1", listener.local_addr().unwrap()),
            model: "test".into(),
            key: String::new(),
        };
        let (sender, cancel) = tokio::sync::oneshot::channel();
        drop(sender);
        assert!(execute(provider, Mode::Test, cancel).is_err());
        listener.set_nonblocking(true).unwrap();
        assert!(listener.accept().is_err());
    }
}

impl Editor {
    pub(super) fn draft(&self, cx: &App) -> Provider {
        Provider {
            root: self
                .root
                .read(cx)
                .value()
                .trim()
                .trim_end_matches('/')
                .to_owned(),
            model: self.model.read(cx).value().trim().to_owned(),
            key: self.key.read(cx).value().trim().to_owned(),
        }
    }
}

impl Workspace {
    fn check_model_draft(&mut self, mode: Mode, cx: &mut Context<Self>) -> Result<()> {
        let editor = self.models.editor.as_mut().context("请打开模型配置")?;
        ensure!(editor.check.pending.is_none(), "正在检查，请稍候");
        let mut provider = editor.draft(cx);
        if mode == Mode::List {
            provider.model = "list".into();
        }
        let mut profile = if let Some(id) = editor.id.as_ref() {
            self.models
                .data
                .profiles
                .iter()
                .find(|r| &r.id == id)
                .cloned()
                .context("模型配置已删除")?
        } else {
            Profile {
                id: "draft".into(),
                root: String::new(),
                model: String::new(),
                label: String::new(),
                encrypted: String::new(),
                temporary_key: String::new(),
            }
        };
        // Reuse the save-time URL and credential rules on an ephemeral copy.
        profile.configure(provider, "测试".into(), editor.clear_key, true)?;
        let provider = profile.provider()?;
        editor.check.invalidate(mode == Mode::List);
        let generation = editor.check.generation;
        let token = editor.root.entity_id();
        let (tx, rx) = oneshot::channel();
        editor.check.pending = Some((mode, tx));
        self.models.error = None;
        cx.spawn(async move |weak, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { execute(provider, mode, rx) })
                .await;
            let _ = weak.update(cx, |this, cx| {
                let Some(editor) = &mut this.models.editor else {
                    return;
                };
                if token != editor.root.entity_id() || generation != editor.check.generation {
                    return;
                }
                let check = &mut editor.check;
                check.pending = None;
                match result {
                    Ok(Response::Names(names)) => {
                        check.names = names;
                        check.page = 0;
                    }
                    Ok(Response::Connected(ms)) => {
                        check.message = Some(format!("连接成功 · {ms} ms，配置尚未保存"))
                    }
                    Err(e) => check.error = Some(e.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
        Ok(())
    }

    pub(super) fn model_checks(&self, edit: &Editor, cx: &mut Context<Self>) -> Div {
        let check = &edit.check;
        const PAGE: usize = 6;
        let busy = check.pending.as_ref().map(|(m, _)| *m);
        let start = check.page * PAGE;
        let pages = check.names.len().div_ceil(PAGE);
        let selected = edit.model.read(cx).value();
        let mut row = div().flex().flex_wrap().items_center().gap_1();
        if let Some(mode) = busy {
            row = row
                .child(palette::tr(if mode == Mode::List {
                    "正在获取…"
                } else {
                    "测试中…"
                }))
                .child(
                    action("取消请求", MUTED).on_click(cx.listener(|this, _, _, cx| {
                        if let Some(edit) = &mut this.models.editor {
                            edit.check.invalidate(false);
                        }
                        cx.notify();
                    })),
                );
        } else {
            for (label, mode) in [("获取模型列表", Mode::List), ("测试连接", Mode::Test)]
            {
                row = row.child(action(label, ACCENT).on_click(cx.listener(
                    move |this, _, _, cx| {
                        if let Err(e) = this.check_model_draft(mode, cx) {
                            if let Some(edit) = &mut this.models.editor {
                                edit.check.message = None;
                                edit.check.error = Some(e.to_string());
                            }
                        }
                        cx.notify();
                    },
                )));
            }
        }
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(row)
            .child(
                div()
                    .text_xs()
                    .text_color(palette::ink(MUTED))
                    .child("测试只发送一条简短消息，可能产生费用。获取列表和测试都不会保存配置。"),
            )
            .when_some(check.error.clone(), |d, e| {
                d.child(div().text_sm().text_color(palette::ink(RED)).child(e))
            })
            .when_some(check.message.clone(), |d, m| {
                d.child(div().text_sm().text_color(palette::ink(ACCENT)).child(m))
            })
            .when(!check.names.is_empty(), |d| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .text_color(palette::ink(MUTED))
                                .child(format!(
                                    "{} 个模型 · {}/{}",
                                    check.names.len(),
                                    check.page + 1,
                                    pages
                                )),
                        )
                        .when(check.page > 0, |d| {
                            d.child(action("上一页", MUTED).on_click(cx.listener(
                                |this, _, _, cx| {
                                    if let Some(edit) = &mut this.models.editor {
                                        edit.check.page = edit.check.page.saturating_sub(1);
                                    }
                                    cx.notify();
                                },
                            )))
                        })
                        .when(check.page + 1 < pages, |d| {
                            d.child(action("下一页", MUTED).on_click(cx.listener(
                                |this, _, _, cx| {
                                    if let Some(edit) = &mut this.models.editor
                                        && (edit.check.page + 1) * PAGE < edit.check.names.len()
                                    {
                                        edit.check.page += 1;
                                    }
                                    cx.notify();
                                },
                            )))
                        }),
                )
                .children(
                    check
                        .names
                        .iter()
                        .enumerate()
                        .skip(start)
                        .take(PAGE)
                        .map(|(i, id)| {
                            let model = id.clone();
                            let tip = id.clone();
                            div()
                                .id(("model-option", i))
                                .cursor_pointer()
                                .rounded_md()
                                .px_2()
                                .py_1()
                                .text_sm()
                                .truncate()
                                .when(selected.as_ref() == id.as_str(), |d| {
                                    d.bg(palette::ink(TINT)).text_color(palette::ink(ACCENT))
                                })
                                .hover(|s| s.bg(palette::ink(TINT)))
                                .child(id.clone())
                                .tooltip(move |w, cx| {
                                    component::tooltip::Tooltip::new(tip.clone()).build(w, cx)
                                })
                                .on_click(cx.listener(move |this, _, w, cx| {
                                    if let Some(edit) = &mut this.models.editor
                                        && edit.check.names.get(i) == Some(&model)
                                    {
                                        edit.model
                                            .update(cx, |s, cx| s.set_value(model.clone(), w, cx));
                                        edit.check.invalidate(false);
                                        cx.notify();
                                    }
                                }))
                        }),
                )
            })
    }
}

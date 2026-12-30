use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Read, Write},
    path::PathBuf,
    process::{Command, Stdio},
    sync::mpsc,
    time::Duration,
};

#[derive(Clone)]
pub struct Thread {
    pub id: String,
    pub title: String,
    pub dir: PathBuf,
}

pub fn valid_id(s: &str) -> bool {
    s.len() == 36
        && s.bytes().enumerate().all(|(i, c)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                c == b'-'
            } else {
                c.is_ascii_hexdigit()
            }
        })
}

pub fn threads(page: Value) -> Result<Vec<Thread>> {
    let data = page["data"].as_array().context("无法读取会话列表")?;
    Ok(data
        .iter()
        .filter_map(|row| {
            let id = row["id"].as_str()?;
            let dir = PathBuf::from(row["cwd"].as_str()?);
            if !valid_id(id) || !dir.is_absolute() {
                return None;
            }
            let title = row["name"]
                .as_str()
                .filter(|s| !s.trim().is_empty())
                .or(row["preview"].as_str())
                .unwrap_or("未命名会话");
            Some(Thread {
                id: id.to_owned(),
                dir,
                title: title.chars().take(160).collect(),
            })
        })
        .collect())
}

pub fn transcript(page: Value) -> Result<String> {
    Ok(history(page, false)?.0)
}
fn inline_png(url: &str) -> Option<Vec<u8>> {
    use base64::Engine;
    let (kind, b64) = url.split_once(',')?;
    if !matches!(
        kind,
        "data:image/png;base64" | "data:image/jpeg;base64" | "data:image/webp;base64"
    ) {
        return None;
    }
    let bytes = base64::engine::general_purpose::STANDARD.decode(b64).ok()?;
    let format = image::guess_format(&bytes).ok()?;
    if !matches!(
        format,
        image::ImageFormat::Png | image::ImageFormat::Jpeg | image::ImageFormat::WebP
    ) {
        return None;
    }
    let mut buffer = std::io::Cursor::new(Vec::new());
    image::load_from_memory_with_format(&bytes, format)
        .ok()?
        .thumbnail(1024, 768)
        .write_to(&mut buffer, image::ImageFormat::Png)
        .ok()?;
    Some(buffer.into_inner())
}
pub fn history(page: Value, include_images: bool) -> Result<(String, Vec<Vec<u8>>)> {
    let mut pictures = vec![];
    let mut body = String::new();
    for turn in page["data"]
        .as_array()
        .context("无法读取会话")?
        .iter()
        .rev()
    {
        for item in turn["items"].as_array().into_iter().flatten() {
            match item["type"].as_str() {
                Some("userMessage") => {
                    body.push_str("## 我\n\n");
                    for part in item["content"].as_array().into_iter().flatten() {
                        if matches!(part["type"].as_str(), Some("image" | "localImage")) {
                            if include_images
                                && pictures.len() < 4
                                && let Some(png) = part["url"].as_str().and_then(inline_png)
                            {
                                pictures.push(png);
                                body.push_str(&format!("[图片 {}]\n\n", pictures.len()));
                            } else {
                                body.push_str("[图片未载入]\n\n")
                            }
                        }
                        if part["type"] == "text" {
                            body.push_str(part["text"].as_str().unwrap_or(""));
                            body.push_str("\n\n");
                        }
                    }
                }
                Some(
                    "commandExecution" | "fileChange" | "mcpToolCall" | "webSearch"
                    | "dynamicToolCall",
                ) => {
                    let kind = match item["type"].as_str() {
                        Some("commandExecution") => "命令",
                        Some("fileChange") => "文件变更",
                        Some("webSearch") => "搜索",
                        _ => "工具调用",
                    };
                    let status = match item["status"].as_str() {
                        Some("completed") => "已完成",
                        Some("failed") => "失败",
                        Some("declined") => "已拒绝",
                        Some("inProgress") => "进行中",
                        _ => "历史记录",
                    };
                    body.push_str(&format!("[{kind} · {status}]\n\n"));
                }
                Some("agentMessage") => {
                    body.push_str("## Codex\n\n");
                    body.push_str(item["text"].as_str().unwrap_or(""));
                    body.push_str("\n\n");
                }
                _ => {}
            }
        }
    }
    if body.len() > 128 * 1024 {
        let start = body.ceil_char_boundary(body.len() - 128 * 1024);
        body = format!("*较早内容已截断*\n\n{}", &body[start..]);
    }
    Ok((body, pictures))
}

#[derive(Clone, Default)]
pub struct Pages {
    cursors: Vec<String>,
    pub next: Option<String>,
}
impl Pages {
    pub fn number(&self) -> usize {
        self.cursors.len() + 1
    }
    pub fn cursor(&self) -> Option<String> {
        self.cursors.last().cloned()
    }
    pub fn step(&self, older: bool) -> Option<Self> {
        let mut page = self.clone();
        if older {
            page.cursors.push(page.next.take()?);
        } else {
            page.cursors.pop()?;
            page.next = None;
        }
        Some(page)
    }
    pub fn received(&mut self, result: &Value) {
        self.next = result["nextCursor"]
            .as_str()
            .filter(|v| !v.is_empty() && v.len() <= 8192 && !self.cursors.iter().any(|s| s == v))
            .map(str::to_owned);
    }
}

fn rpc(
    mut input: impl Write,
    output: impl Read,
    id: Option<String>,
    cursor: Option<String>,
) -> Result<Value> {
    writeln!(
        input,
        "{}",
        json!({"id":1,"method":"initialize","params":{"clientInfo":{"name":"my_assistant","version":env!("CARGO_PKG_VERSION")}}})
    )?;
    input.flush()?;
    let mut initialized = false;
    for line in BufReader::new(output).lines() {
        let response: Value = serde_json::from_str(&line?)?;
        if response.get("method").is_some() {
            continue;
        }
        if response["id"] == 1 && !initialized {
            ensure!(response.get("result").is_some(), "Codex 初始化失败");
            initialized = true;
            writeln!(input, "{}", json!({"method":"initialized","params":{}}))?;
            let req = match &id {
                None => {
                    json!({"id":2,"method":"thread/list","params":{"limit":40,"sortKey":"updated_at","currentAccountOnly":true,"cursor":cursor}})
                }
                Some(id) => {
                    json!({"id":2,"method":"thread/turns/list","params":{"threadId":id,"itemsView":"full","limit":10,"sortDirection":"desc","cursor":cursor}})
                }
            };
            writeln!(input, "{req}")?;
            input.flush()?;
        } else if response["id"] == 2 && initialized {
            return response
                .get("result")
                .cloned()
                .context("Codex 请求失败，请检查 CLI 版本与登录状态");
        }
    }
    bail!("Codex 会话读取中断")
}

pub fn read(id: Option<String>, cursor: Option<String>) -> Result<Value> {
    ensure!(id.as_deref().is_none_or(valid_id), "无效的会话编号");
    let mut command = Command::new("codex.exe");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let mut child = command
        .arg("app-server")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .context("启动 Codex CLI 失败")?;
    let input = child.stdin.take().unwrap();
    let output = child.stdout.take().unwrap();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(rpc(input, output, id, cursor));
    });
    let result = rx.recv_timeout(Duration::from_secs(15));
    let _ = child.kill();
    let _ = child.wait();
    result.context("等待 Codex 超时")?
}

#[test]
fn history_only_reads_visible_messages() -> Result<()> {
    let fixture = concat!(
        r#"{"id":1,"result":{}}"#,
        "\n",
        r#"{"id":2,"result":{"data":[{"items":[{"type":"commandExecution","text":"private"},{"type":"agentMessage","text":"hello"}]}]}}"#
    );
    let mut input = Vec::new();
    let result = rpc(
        &mut input,
        fixture.as_bytes(),
        Some("01a2a5b7-94fe-7d22-8356-06048c6e61b1".into()),
        Some("turns2".into()),
    )?;
    assert_eq!(
        transcript(result)?,
        "[命令 · 历史记录]\n\n## Codex\n\nhello\n\n"
    );
    let request = String::from_utf8(input)?;
    assert!(request.contains("thread/turns/list") && request.contains("turns2"));
    assert!(!valid_id("--help"));
    assert!(valid_id("01a2a5b7-94fe-7d22-8356-06048c6e61b1"));
    Ok(())
}

#[test]
fn pagination_and_repeated_cursor() -> Result<()> {
    let mut pages = Pages::default();
    assert!(pages.step(false).is_none());
    assert!(pages.step(true).is_none());
    pages.received(&json!({"nextCursor":"second"}));
    let mut second = pages.step(true).unwrap();
    assert_eq!(second.number(), 2);
    assert_eq!(second.step(false).unwrap().cursor(), None);
    let reply =
        "{\"id\":1,\"result\":{}}\n{\"id\":2,\"result\":{\"data\":[],\"nextCursor\":\"second\"}}\n";
    let mut input = vec![];
    let data = rpc(&mut input, reply.as_bytes(), None, second.cursor())?;
    let request: Value = serde_json::from_str(String::from_utf8(input)?.lines().last().unwrap())?;
    assert_eq!(request["method"], "thread/list");
    assert_eq!(request["params"]["cursor"], "second");
    second.received(&data);
    assert!(second.step(true).is_none());
    Ok(())
}

#[test]
fn history_ignores_external_resources() -> Result<()> {
    use base64::Engine;
    let mut buffer = std::io::Cursor::new(Vec::new());
    image::DynamicImage::new_rgba8(2, 2).write_to(&mut buffer, image::ImageFormat::Png)?;
    let url = format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(buffer.into_inner())
    );
    let (text, pics) = history(
        json!({"data":[{"items":[{"type":"userMessage","content":[{"type":"image","url":url},{"type":"image","url":"https://example.invalid/secret"},{"type":"localImage","path":"secret"}]},{"type":"commandExecution","status":"completed","command":"secret","aggregatedOutput":"secret"}]}]}),
        true,
    )?;
    assert_eq!(pics.len(), 1);
    assert!(!text.contains("secret"));
    assert!(text.contains("已完成"));
    Ok(())
}

#[test]
fn large_image_chat_round_trip() -> Result<()> {
    use image::ImageEncoder;
    use image::codecs::png::{CompressionType, FilterType, PngEncoder};
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("large.png");
    let file = std::fs::File::create(&path)?;
    PngEncoder::new_with_quality(file, CompressionType::Uncompressed, FilterType::NoFilter)
        .write_image(&vec![42; 5000 * 5000], 5000, 5000, image::ExtendedColorType::L8)?;
    assert!(path.metadata()?.len() > 8 * 1024 * 1024);
    let url = super::chat::attachment(&path).unwrap();
    let preview = inline_png(&url).unwrap();
    assert_eq!(image::load_from_memory(&preview)?.width(), 768);
    Ok(())
}

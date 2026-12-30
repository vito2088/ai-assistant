//! Native adaptation of src-tauri/src/ai/ai_codex_chat.rs. No desktop commands over IPC.
use serde_json::{Value, json};
use std::{collections::HashMap, path::PathBuf, process::Stdio, time::Duration};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader, Lines, Take},
    process::{Child, ChildStdin, ChildStdout},
    sync::mpsc,
    time::timeout,
};
fn thread_id(s: &str) -> Result<String, String> {
    if super::codex::valid_id(s) {
        Ok(s.into())
    } else {
        Err("会话编号无效".into())
    }
}
fn command() -> tokio::process::Command {
    let mut cmd = tokio::process::Command::new("codex.exe");
    cmd.arg("app-server");
    cmd
}
pub(super) struct Server {
    child: Child,
    input: ChildStdin,
    lines: Lines<BufReader<Take<ChildStdout>>>,
}

impl Server {
    async fn connect(mut command: tokio::process::Command) -> Result<Self, String> {
        #[cfg(windows)]
        command.creation_flags(0x08000000);
        let mut child = command
            .kill_on_drop(true)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("启动 Codex 失败：{e}"))?;
        let input = child.stdin.take().ok_or("无法连接 Codex")?;
        let lines = BufReader::new(
            child
                .stdout
                .take()
                .ok_or("无法读取 Codex")?
                .take(128 * 1024 * 1024),
        )
        .lines();
        let mut server = Self {
            child,
            input,
            lines,
        };
        server
            .call(
                1,
                "initialize",
                json!({"clientInfo":{"name":"my_assistant","version":env!("CARGO_PKG_VERSION")}}),
            )
            .await?;
        server
            .write(json!({"method":"initialized","params":{}}))
            .await?;
        Ok(server)
    }
    async fn write(&mut self, v: Value) -> Result<(), String> {
        self.input
            .write_all(format!("{v}\n").as_bytes())
            .await
            .map_err(|e| e.to_string())
    }
    async fn read(&mut self) -> Result<Value, String> {
        let line = self
            .lines
            .next_line()
            .await
            .map_err(|e| e.to_string())?
            .ok_or("Codex 连接已断开，请检查安装版本、配置与登录状态")?;
        serde_json::from_str(&line).map_err(|_| "Codex 返回了无效消息".into())
    }
    async fn unsupported(&mut self, id: &Value) -> Result<(), String> {
        self.write(json!({"id":id,"error":{"code":-32601,"message":"Unsupported client request"}}))
            .await
    }
    pub(super) async fn call(
        &mut self,
        id: u32,
        method: &str,
        params: Value,
    ) -> Result<Value, String> {
        self.write(json!({"id":id,"method":method,"params":params}))
            .await?;
        loop {
            let mut v = self.read().await?;
            if v.get("method").is_some() {
                if v.get("id").is_some() {
                    self.unsupported(&v["id"]).await?;
                }
                continue;
            }
            if v["id"] != id {
                continue;
            }
            if let Some(message) = v["error"]["message"].as_str() {
                return Err(message.chars().take(1600).collect());
            }
            return Ok(v["result"].take());
        }
    }
    pub(super) async fn finish(self) {
        let Self {
            mut child, input, ..
        } = self;
        drop(input);
        let _ = timeout(Duration::from_millis(800), child.wait()).await;
    }
}

fn visible_item(item: &Value) -> Option<Value> {
    let id = &item["id"];
    let kind = item["type"].as_str()?;
    match kind {
        "userMessage" => {
            let content:Vec<_>=item["content"].as_array()?.iter().filter_map(|part|match part["type"].as_str()?{
                "text"=>Some(json!({"text":part["text"].as_str()?})),
                "localImage"=>Some(json!({"path":part["path"].as_str()?})),
                "image"=>Some(json!({"image":part["url"].as_str().filter(|s|s.starts_with("data:image/")).unwrap_or("")})),
                _=>None,
            }).collect();
            Some(json!({"type":kind,"id":id,"content":content}))
        }
        "agentMessage" | "plan" => {
            Some(json!({"type":kind,"id":id,"text":item["text"],"phase":item["phase"]}))
        }
        "fileChange" if item["status"] == "completed" => {
            Some(json!({"type":kind,"id":id,"changes":item["changes"]}))
        }
        _ => None,
    }
}

pub enum Control {
    Stop,
    Decide { key: String, allow: bool },
    Steer { text: String },
}
fn validate_text(text: &str) -> Result<(), String> {
    if text.trim().is_empty() || text.len() > 96000 {
        return Err("消息为空或过长".into());
    }
    Ok(())
}

pub struct Message {
    pub thread_id: Option<String>,
    pub cwd: String,
    pub text: String,
    pub images: Vec<String>,
}

async fn run_turn(
    server: &mut Server,
    message: Message,
    events: &async_channel::Sender<Value>,
    rx: &mut mpsc::Receiver<Control>,
) -> Result<(), String> {
    if rx.is_closed() {
        return Err("任务已停止".into());
    }
    let mut params = json!({"cwd":message.cwd,"sandbox":"read-only","approvalPolicy":"on-request"});
    let method = if let Some(id) = &message.thread_id {
        params["threadId"] = json!(thread_id(id)?);
        params["excludeTurns"] = json!(true);
        "thread/resume"
    } else {
        "thread/start"
    };
    let session = tokio::select! {
        r=timeout(Duration::from_secs(30),server.call(2,method,params))=>r.map_err(|_|"Codex 会话启动超时")??,
        _=rx.recv()=>return Err("任务已停止".into())
    };
    let thread = thread_id(
        session["thread"]["id"]
            .as_str()
            .ok_or("未获得 Codex 会话编号")?,
    )?;
    if message.thread_id.as_ref().is_some_and(|id| id != &thread) {
        return Err("返回的 Codex 会话不匹配".into());
    }
    if session["sandbox"]["type"] != "readOnly" && session["sandbox"]["type"] != "read-only" {
        return Err("Codex 未确认只读沙箱，已停止".into());
    }
    let emit = |v: Value| {
        events
            .send_blocking(v)
            .map_err(|_| "聊天窗口已关闭".to_owned())
    };
    emit(
        json!({"type":"session","threadId":thread,"model":session["model"],"effort":session["reasoningEffort"],"sandbox":session["sandbox"]["type"]}),
    )?;
    let mut input = vec![json!({"type":"text","text":message.text,"text_elements":[]})];
    for url in message.images {
        input.push(json!({"type":"image","url":url}));
    }
    if rx.is_closed() || matches!(rx.try_recv(), Ok(Control::Stop)) {
        return Err("任务已停止".into());
    }
    let started = tokio::select! {
        r=timeout(Duration::from_secs(45),server.call(3,"turn/start",json!({"threadId":thread,"input":input})))=>r.map_err(|_|"Codex 本轮启动超时")??,
        _=rx.recv()=>return Err("任务已停止".into())
    };
    let turn = started["turn"]["id"]
        .as_str()
        .ok_or("Codex 未启动本轮对话")?;
    emit(json!({"type":"started","turnId":turn}))?;
    let mut approvals = HashMap::<String, Value>::new();
    let mut steering = HashMap::<u32, String>::new();
    let mut seq = 10u32;
    loop {
        let event = tokio::select! {
            ctrl=rx.recv()=> {
                match ctrl{
                    Some(Control::Stop)|None=>{
                        let _=timeout(Duration::from_secs(3),server.call(4,"turn/interrupt",json!({"threadId":thread,"turnId":turn}))).await;
                        return Err("任务已停止".into());
                    }
                    Some(Control::Decide{key,allow})=>{
                        if let Some(id)=approvals.remove(&key){
                            server.write(json!({"id":id,"result":{"decision":if allow{"accept"}else{"decline"}}})).await?;
                        }
                    }
                    Some(Control::Steer{text})=>{
                        seq+=1;
                        server.write(json!({"id":seq,"method":"turn/steer","params":{"threadId":thread,"expectedTurnId":turn,"input":[{"type":"text","text":text,"text_elements":[]}]}})).await?;
                        steering.insert(seq,text);
                    }
                }
                continue
            }
            event=server.read()=>event?
        };
        let p = &event["params"];
        let method = event["method"].as_str().unwrap_or("");
        if let Some(id) = event.get("id") {
            if method.is_empty() {
                if let Some(text) = id.as_u64().and_then(|n| steering.remove(&(n as u32))) {
                    emit(json!({"type":"steered","text":text,"error":event["error"]["message"]}))?;
                }
            } else if matches!(
                method,
                "item/commandExecution/requestApproval" | "item/fileChange/requestApproval"
            ) && p["threadId"] == thread
                && p["turnId"] == turn
            {
                seq += 1;
                let key = seq.to_string();
                approvals.insert(key.clone(), id.clone());
                emit(
                    json!({"type":"approval","key":key,"command":p["command"],"reason":p["reason"],"cwd":p["cwd"],"root":p["grantRoot"],"file":method.contains("fileChange")}),
                )?;
            } else {
                server.unsupported(id).await?;
                emit(json!({"type":"unsupported","name":method}))?;
            }
            continue;
        }
        if p["threadId"] != thread {
            continue;
        }
        if method == "turn/completed" && p["turn"]["id"] == turn {
            return match p["turn"]["status"].as_str() {
                Some("completed") => Ok(()),
                Some("interrupted") => Err("任务已停止".into()),
                _ => Err(p["turn"]["error"]["message"]
                    .as_str()
                    .unwrap_or("Codex 执行失败")
                    .to_owned()),
            };
        }
        if p["turnId"] != turn {
            continue;
        }
        match method {
            "item/agentMessage/delta" => {
                emit(json!({"type":"delta","id":p["itemId"],"text":p["delta"]}))?
            }
            "item/completed" => {
                if let Some(item) = visible_item(&p["item"]) {
                    if item["type"] != "userMessage" {
                        emit(json!({"type":"item","item":item}))?;
                    }
                }
            }
            "item/started" if p["item"]["type"] == "commandExecution" => {
                emit(json!({"type":"activity","text":p["item"]["command"]}))?
            }
            _ => (),
        }
    }
}

pub struct Run {
    pub control: mpsc::Sender<Control>,
    pub events: async_channel::Receiver<Value>,
}
pub fn attachment(path: &std::path::Path) -> Result<String, String> {
    use base64::Engine;
    let data = std::fs::read(path).map_err(|_| "图片不可读")?;
    let mime = if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        "png"
    } else if data.starts_with(b"\xff\xd8\xff") {
        "jpeg"
    } else if data.starts_with(b"RIFF") && data.get(8..12) == Some(b"WEBP") {
        "webp"
    } else {
        return Err("仅支持 PNG、JPEG 或 WebP".into());
    };
    Ok(format!(
        "data:image/{mime};base64,{}",
        base64::engine::general_purpose::STANDARD.encode(data)
    ))
}

pub fn start(message: Message) -> Result<Run, String> {
    validate_text(&message.text)?;
    let cwd = PathBuf::from(&message.cwd);
    if !cwd.is_absolute() || !cwd.is_dir() {
        return Err("请选择有效目录".into());
    }
    if message.images.len() > 4 {
        return Err("最多 4 张图片".into());
    }
    let (control, mut rx) = mpsc::channel(16);
    let (tx, events) = async_channel::bounded(128);
    std::thread::Builder::new()
        .name("codex-chat".into())
        .spawn(move || {
            let result = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|e| e.to_string())
                .and_then(|rt| {
                    rt.block_on(async {
                        timeout(Duration::from_secs(3600), async {
                            let mut server = tokio::select! {
                                r=timeout(Duration::from_secs(30),Server::connect(command()))=>r.map_err(|_|"Codex 连接超时")??,
                                _=rx.recv()=>return Err("任务已停止".into())
                            };
                            let result = run_turn(&mut server, message, &tx, &mut rx).await;
                            server.finish().await;
                            result
                        })
                        .await
                        .map_err(|_| "对话超时".to_string())?
                    })
                });
            let _ = tx.send_blocking(json!({"type":"end","error":result.err()}));
        })
        .map_err(|e| e.to_string())?;
    Ok(Run { control, events })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    #[ignore = "requires installed Codex; uses an isolated home and a local mock model"]
    async fn native_chat_streams_and_resumes_locally() {
        use tokio::net::TcpListener;
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let home = tempfile::tempdir().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let cwd = dir.path().to_string_lossy().into_owned();
        let config = format!(
            r#"
model_provider = "fixture"
model = "gpt-5"
[model_providers.fixture]
name = "fixture"
base_url = "http://{address}/v1"
wire_api = "responses"
requires_openai_auth = false
supports_websockets = false
"#
        );
        std::fs::write(home.path().join("config.toml"), config).unwrap();
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                tokio::spawn(async move {
                    let mut buffer = Vec::new();
                    let mut read = BufReader::new(&mut socket);
                    let mut length = 0;
                    while read
                        .read_until(b'\n', &mut buffer)
                        .await
                        .unwrap_or_default()
                        > 0
                    {
                        if buffer == b"\r\n" {
                            break;
                        }
                        if let Some(n) = String::from_utf8_lossy(&buffer)
                            .to_lowercase()
                            .strip_prefix("content-length:")
                        {
                            length = n.trim().parse().unwrap();
                        }
                        buffer.clear();
                    }
                    if length > 8 * 1024 * 1024 {
                        return;
                    }
                    let mut body = vec![0; length];
                    let _ = read.read_exact(&mut body).await;
                    let msg = json!({"id":"msg_test","type":"message","role":"assistant","content":[{"type":"output_text","text":"local reply"}]});
                    let events = [
                        json!({"type":"response.created","response":{"id":"resp_test"}}),
                        json!({"type":"response.output_item.added","item":{"id":"msg_test","type":"message","role":"assistant","content":[]}}),
                        json!({"type":"response.output_text.delta","item_id":"msg_test","delta":"local reply"}),
                        json!({"type":"response.output_item.done","item":msg}),
                        json!({"type":"response.completed","response":{"id":"resp_test","status":"completed","output":[msg]}}),
                    ];
                    let data = events
                        .iter()
                        .map(|e| format!("event: {}\ndata: {e}\n\n", e["type"].as_str().unwrap()))
                        .collect::<String>();
                    let _=socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{data}",data.len()).as_bytes()).await;
                });
            }
        });
        let mut cli = crate::services::cli::command("cli:codex").unwrap();
        cli.env("CODEX_HOME", home.path())
            .env_remove("OPENAI_API_KEY")
            .env_remove("CODEX_API_KEY")
            .env_remove("CODEX_THREAD_ID");
        let answer = timeout(
            Duration::from_secs(30),
            crate::services::cli::communicate(cli, b"testing"),
        )
        .await
        .unwrap()
        .unwrap();
        assert_eq!(answer, "local reply");
        let mut thread = None;
        for _ in 0..2 {
            let mut command = command();
            command
                .env("CODEX_HOME", home.path())
                .env_remove("OPENAI_API_KEY")
                .env_remove("CODEX_API_KEY")
                .env_remove("CODEX_THREAD_ID")
                .current_dir(&cwd);
            let mut server = Server::connect(command).await.unwrap();
            let msg = Message {
                thread_id: thread.clone(),
                cwd: cwd.clone(),
                text: "test".into(),
                images: vec![],
            };
            let (_tx, mut rx) = mpsc::channel(4);
            let (events, log) = async_channel::bounded(200);
            timeout(
                Duration::from_secs(30),
                run_turn(&mut server, msg, &events, &mut rx),
            )
            .await
            .unwrap()
            .unwrap();
            server.finish().await;
            let items = std::iter::from_fn(|| log.try_recv().ok()).collect::<Vec<_>>();
            thread = Some(items[0]["threadId"].as_str().unwrap().to_owned());
            assert!(items.iter().any(|i| i["type"] == "delta"), "{items:?}");
            assert!(
                items.iter().any(|i| i["item"]["text"] == "local reply"),
                "{items:?}"
            );
        }
    }
    #[test]
    fn no_private_or_tool_output() {
        for ty in [
            "commandExecution",
            "reasoning",
            "mcpToolCall",
            "dynamicToolCall",
        ] {
            assert!(visible_item(&json!({"type":ty,"text":"sensitive"})).is_none());
        }
        assert!(visible_item(&json!({"type":"fileChange","status":"failed"})).is_none());
    }
}

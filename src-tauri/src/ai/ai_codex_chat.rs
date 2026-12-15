//! App Server stdio client. Only displayable messages and completed edits reach the webview.
use super::{ai_cli, binary, main_only, thread_id, truncate};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    path::PathBuf,
    process::Stdio,
    sync::{Mutex, OnceLock},
    time::Duration,
};
use tauri::{ipc::Channel, WebviewWindow};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader, Lines, Take},
    process::{Child, ChildStdin, ChildStdout},
    sync::mpsc,
    time::timeout,
};

pub(super) struct Server {
    child: Child,
    input: ChildStdin,
    lines: Lines<BufReader<Take<ChildStdout>>>,
}

impl Server {
    pub(super) async fn start(path: PathBuf) -> Result<Self, String> {
        let mut command =
            tokio::process::Command::from(ai_cli::prepare(&path, &["app-server".into()])?);
        command.envs(super::proxy_env());
        Self::connect(command).await
    }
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
                return Err(truncate(message, 1600).into());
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
                "image"=>Some(json!({"image":part["url"].as_str().filter(|s|s.starts_with("data:image/")&&s.len()<12*1024*1024).unwrap_or("")})),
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

async fn history(server: &mut Server, id: &str, cursor: Option<String>) -> Result<Value, String> {
    let page=server.call(2,"thread/turns/list",json!({"threadId":thread_id(id)?,"itemsView":"full","limit":10,"sortDirection":"desc","cursor":cursor})).await?;
    let turns:Vec<_>=page["data"].as_array().ok_or("无法读取对话内容")?.iter().rev().map(|turn|{
        let items:Vec<_>=turn["items"].as_array().into_iter().flatten().filter_map(visible_item).collect();
        json!({"id":turn["id"],"items":items,"startedAt":turn["startedAt"],"durationMs":turn["durationMs"],"error":turn["error"]["message"]})
    }).collect();
    Ok(json!({"turns":turns,"cursor":page["nextCursor"]}))
}

async fn path() -> Result<PathBuf, String> {
    tauri::async_runtime::spawn_blocking(binary)
        .await
        .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn ai_codex_history(
    window: WebviewWindow,
    id: String,
    cursor: Option<String>,
) -> Result<Value, String> {
    main_only(&window)?;
    if cursor.as_ref().is_some_and(|s| s.len() > 4096) {
        return Err("无效的历史位置".into());
    }
    timeout(Duration::from_secs(30), async {
        let mut server = Server::start(path().await?).await?;
        let result = history(&mut server, &id, cursor).await;
        server.finish().await;
        result
    })
    .await
    .map_err(|_| "读取 Codex 历史超时")?
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Control {
    Stop,
    Decide { key: String, allow: bool },
    Steer { text: String },
}
type Runs = Mutex<HashMap<String, mpsc::Sender<Control>>>;
fn runs() -> &'static Runs {
    static RUNS: OnceLock<Runs> = OnceLock::new();
    RUNS.get_or_init(Default::default)
}

#[tauri::command]
pub fn ai_codex_control(window: WebviewWindow, id: String, control: Control) -> Result<(), String> {
    main_only(&window)?;
    if let Control::Steer { text } = &control {
        validate_text(text)?;
    }
    runs()
        .lock()
        .map_err(|_| "会话不可用")?
        .get(&id)
        .ok_or("任务已结束")?
        .try_send(control)
        .map_err(|_| "无法发送操作".into())
}

fn validate_text(text: &str) -> Result<(), String> {
    if text.trim().is_empty() || text.len() > 96000 {
        return Err("消息为空或过长".into());
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Message {
    thread_id: Option<String>,
    cwd: String,
    text: String,
    images: Vec<String>,
}

async fn run_turn(
    server: &mut Server,
    message: Message,
    events: &Channel<Value>,
    rx: &mut mpsc::Receiver<Control>,
) -> Result<(), String> {
    let mut params = json!({"cwd":message.cwd});
    let method = if let Some(id) = &message.thread_id {
        params["threadId"] = json!(thread_id(id)?);
        params["excludeTurns"] = json!(true);
        "thread/resume"
    } else {
        "thread/start"
    };
    let session = server.call(2, method, params).await?;
    let thread = thread_id(
        session["thread"]["id"]
            .as_str()
            .ok_or("未获得 Codex 会话编号")?,
    )?;
    if message.thread_id.as_ref().is_some_and(|id| id != &thread) {
        return Err("返回的 Codex 会话不匹配".into());
    }
    let emit = |v: Value| events.send(v).map_err(|_| "聊天窗口已关闭".to_owned());
    emit(
        json!({"type":"session","threadId":thread,"model":session["model"],"effort":session["reasoningEffort"],"sandbox":session["sandbox"]["type"]}),
    )?;
    let mut input = vec![json!({"type":"text","text":message.text,"text_elements":[]})];
    for url in message.images {
        input.push(json!({"type":"image","url":url}));
    }
    if let Ok(Control::Stop) = rx.try_recv() {
        return Err("任务已停止".into());
    }
    let started = server
        .call(3, "turn/start", json!({"threadId":thread,"input":input}))
        .await?;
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
                let key = uuid::Uuid::new_v4().to_string();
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

#[tauri::command]
pub async fn ai_codex_run(
    window: WebviewWindow,
    id: String,
    message: Message,
    on_event: Channel<Value>,
) -> Result<(), String> {
    main_only(&window)?;
    thread_id(&id)?;
    validate_text(&message.text)?;
    let cwd = std::path::Path::new(&message.cwd);
    if !cwd.is_absolute() || !cwd.is_dir() {
        return Err("工作目录不存在".into());
    }
    if message.images.len() > 4
        || message.images.iter().any(|url| {
            url.len() > 12 * 1024 * 1024
                || ![
                    "data:image/png;base64,",
                    "data:image/jpeg;base64,",
                    "data:image/webp;base64,",
                ]
                .iter()
                .any(|prefix| url.starts_with(prefix))
        })
    {
        return Err("图片引用格式或大小无效".into());
    }
    let (tx, mut rx) = mpsc::channel(16);
    {
        let mut active = runs().lock().map_err(|_| "会话不可用")?;
        if active.contains_key(&id) || active.len() >= 4 {
            return Err("已有任务正在执行".into());
        }
        active.insert(id.clone(), tx);
    }
    let result = timeout(Duration::from_secs(3600), async {
        let mut server = Server::start(path().await?).await?;
        let result = run_turn(&mut server, message, &on_event, &mut rx).await;
        server.finish().await;
        result
    })
    .await
    .map_err(|_| "Codex 执行超时".to_owned())
    .and_then(|v| v);
    runs().lock().map_err(|_| "会话不可用")?.remove(&id);
    result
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
        let mut thread = None;
        for _ in 0..2 {
            let mut command = tokio::process::Command::from(
                ai_cli::prepare(&binary().unwrap(), &["app-server".into()]).unwrap(),
            );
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
            let log = std::sync::Arc::new(Mutex::new(Vec::new()));
            let output = log.clone();
            let events = Channel::new(move |body| {
                if let tauri::ipc::InvokeResponseBody::Json(raw) = body {
                    output
                        .lock()
                        .unwrap()
                        .push(serde_json::from_str::<Value>(&raw).unwrap());
                }
                Ok(())
            });
            timeout(
                Duration::from_secs(30),
                run_turn(&mut server, msg, &events, &mut rx),
            )
            .await
            .unwrap()
            .unwrap();
            server.finish().await;
            let items = log.lock().unwrap();
            thread = Some(items[0]["threadId"].as_str().unwrap().to_owned());
            assert!(items.iter().any(|i| i["type"] == "delta"), "{items:?}");
            assert!(
                items.iter().any(|i| i["item"]["text"] == "local reply"),
                "{items:?}"
            );
        }
    }
    #[tokio::test]
    #[ignore = "reads the current local Codex thread without sending messages"]
    async fn current_history() {
        let mut server = Server::start(binary().unwrap()).await.unwrap();
        let page = history(
            &mut server,
            &std::env::var("CODEX_THREAD_ID").unwrap(),
            None,
        )
        .await
        .unwrap();
        assert!(page["turns"].as_array().unwrap().iter().any(|t| t["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|i| i["type"] == "userMessage")));
        server.finish().await;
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

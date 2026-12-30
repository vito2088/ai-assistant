use super::*;
use std::io::{BufRead, BufReader, Read};
use std::time::Duration;

pub(super) enum Event {
    Delta(String),
    Finished(Result<()>),
}
pub(super) fn run(
    provider: provider::Provider,
    messages: Value,
    tx: &async_channel::Sender<Event>,
) -> Result<()> {
    let url = provider.endpoint()?;
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(120))
        .redirect(reqwest::redirect::Policy::none())
        .build()?;
    let mut request = client.post(url);
    if !provider.key.is_empty() {
        request = request.bearer_auth(provider.key);
    }
    let response = request
        .json(&json!({"model":provider.model,"messages":messages,"stream":true}))
        .send()
        .map_err(|_| anyhow::anyhow!("连接模型失败，请检查网络和服务地址"))?;
    ensure!(
        response.status().is_success(),
        "模型服务返回 HTTP {}",
        response.status().as_u16()
    );
    let sse = response
        .headers()
        .get("content-type")
        .and_then(|h| h.to_str().ok())
        .is_some_and(|s| s.starts_with("text/event-stream"));
    let mut reader = BufReader::new(response.take(4 * 1024 * 1024));
    let mut bytes = 0;
    let mut emit = |part: &str| -> Result<()> {
        if !part.is_empty() {
            bytes += part.len();
            ensure!(bytes <= 256 * 1024, "回复超过长度限制");
            tx.send_blocking(Event::Delta(part.to_owned()))
                .map_err(|_| anyhow::anyhow!("已停止"))?;
        }
        Ok(())
    };
    if sse {
        let mut line = String::new();
        let mut finished = false;
        loop {
            line.clear();
            if reader.read_line(&mut line)? == 0 {
                break;
            }
            if tx.is_closed() {
                return Ok(());
            }
            let Some(data) = line.trim().strip_prefix("data:").map(str::trim) else {
                continue;
            };
            if data == "[DONE]" {
                finished = true;
                break;
            }
            if data.is_empty() {
                continue;
            }
            let packet: Value = serde_json::from_str(data).context("无法解析模型数据")?;
            ensure!(packet.get("error").is_none(), "模型服务中断");
            let choice = &packet["choices"][0];
            if let Some(part) = choice["delta"]["content"].as_str() {
                emit(part)?;
            }
            if !choice["finish_reason"].is_null() {
                finished = true;
            }
        }
        ensure!(finished, "模型回复中断，请重试");
    } else {
        let packet: Value = serde_json::from_reader(reader).context("无法解析服务响应")?;
        emit(
            packet["choices"][0]["message"]["content"]
                .as_str()
                .context("未收到文本回复")?,
        )?;
    }
    ensure!(bytes > 0, "未收到文本回复");
    Ok(())
}

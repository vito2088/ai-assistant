use super::browser::allowed;
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{env, time::Duration};

#[derive(Clone)]
pub struct Provider {
    pub root: String,
    pub model: String,
    pub key: String,
}

impl Provider {
    pub fn from_env() -> Self {
        Self {
            root: env::var("ASSISTANT_AI_BASE_URL").unwrap_or_default(),
            model: env::var("ASSISTANT_AI_MODEL").unwrap_or_default(),
            key: env::var("ASSISTANT_AI_KEY").unwrap_or_default(),
        }
    }

    pub fn endpoint(&self) -> Result<url::Url> {
        ensure!(
            !self.root.is_empty() && !self.model.is_empty(),
            "请在浏览器设置中配置模型服务和模型名"
        );
        let url = url::Url::parse(&format!(
            "{}/chat/completions",
            self.root.trim_end_matches('/')
        ))?;
        ensure!(
            allowed(url.as_str())
                && url.query().is_none()
                && url.fragment().is_none()
                && (url.scheme() == "https"
                    || matches!(url.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"))),
            "模型服务需要 HTTPS 或本地地址"
        );
        Ok(url)
    }
}

pub fn complete(provider: Provider, messages: Value) -> Result<String> {
    let url = provider.endpoint()?;
    let model = provider.model;
    let client = reqwest::blocking::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(45))
        .build()?;
    let mut req = client.post(url);
    if !provider.key.is_empty() {
        req = req.bearer_auth(provider.key);
    }
    let response: Value = req
        .json(&json!({"model":model,"messages":messages,"stream":false}))
        .send()
        .and_then(|res| res.error_for_status())
        .and_then(|res| res.json())
        .map_err(reqwest::Error::without_url)?;
    let raw = response["choices"][0]["message"]["content"]
        .as_str()
        .context("模型响应为空")?;
    ensure!(
        !raw.trim().is_empty() && raw.len() <= 256 * 1024,
        "模型响应为空或过长"
    );
    Ok(raw.to_owned())
}

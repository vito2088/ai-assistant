//! Text-only collaboration workers. No shell, project working directory or implicit stdin.
use anyhow::{Context, Result, ensure};
use std::{process::Stdio, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    process::Command,
    sync::oneshot,
};
pub fn is_cli(name: &str) -> bool {
    name.starts_with("cli:")
}
pub(super) fn command(name: &str) -> Result<Command> {
    let mut cmd = match name {
        "cli:claude" => {
            let mut c = Command::new("claude.exe");
            c.args([
                "-p",
                "--output-format",
                "text",
                "--no-session-persistence",
                "--strict-mcp-config",
                "--tools",
                "",
                "--permission-mode",
                "plan",
            ]);
            c
        }
        _ => anyhow::bail!("未知 CLI 成员"),
    };
    #[cfg(windows)]
    cmd.creation_flags(0x08000000);
    cmd.env_remove("ASSISTANT_AI_KEY")
        .env_remove("ASSISTANT_AI_BASE_URL");
    Ok(cmd)
}
pub(super) async fn communicate(mut cmd: Command, input: &[u8]) -> Result<String> {
    let dir = tempfile::tempdir()?;
    let mut child = cmd
        .current_dir(dir.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .context("找不到 CLI，请检查 PATH 和登录状态")?;
    let mut stdin = child.stdin.take().context("无法写入")?;
    let mut stdout = child
        .stdout
        .take()
        .context("无法读取")?
        .take(1024 * 1024 + 1);
    let mut output = Vec::new();
    tokio::try_join!(
        async move {
            stdin.write_all(input).await?;
            stdin.shutdown().await
        },
        stdout.read_to_end(&mut output)
    )?;
    ensure!(output.len() <= 1024 * 1024, "CLI 输出超过 1 MiB");
    ensure!(
        child.wait().await?.success(),
        "CLI 运行失败，请检查版本、登录和配额"
    );
    let text = String::from_utf8(output)?;
    ensure!(!text.trim().is_empty(), "CLI 没有返回文字");
    Ok(text.trim().to_owned())
}
pub fn run(name: &str, messages: serde_json::Value, stop: oneshot::Receiver<()>) -> Result<String> {
    let cmd = command(name)?;
    let input = format!(
        "请根据下面按时间顺序排列的对话完成最后的任务。只输出答复，不调用工具或访问文件。\n{messages}\n"
    );
    tokio::runtime::Builder::new_current_thread().enable_all().build()?.block_on(async{
        tokio::select!{
            biased;
            _=stop=>anyhow::bail!("任务已停止"),
            result=tokio::time::timeout(Duration::from_secs(300),communicate(cmd,input.as_bytes()))=>result.context("CLI 处理超时")?
        }
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixed_programs_and_cancel() {
        assert!(command("cmd.exe").is_err());
        assert!(command("cli:codex").is_err());
        {
            let name = "cli:claude";
            let (tx, rx) = oneshot::channel();
            tx.send(()).unwrap();
            assert_eq!(
                run(name, serde_json::json!([]), rx)
                    .unwrap_err()
                    .to_string(),
                "任务已停止"
            );
        }
    }
    #[cfg(windows)]
    #[tokio::test]
    async fn sends_prompt_via_stdin() -> Result<()> {
        let mut cmd = Command::new("powershell.exe");
        cmd.args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "[Console]::Write([Console]::In.ReadToEnd())",
        ])
        .creation_flags(0x08000000);
        let sample = b"hello & echo literal | $env:USERNAME";
        assert_eq!(communicate(cmd, sample).await?.as_bytes(), sample);
        Ok(())
    }
}

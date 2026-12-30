pub mod cli;
pub mod documents;
#[cfg(windows)]
pub(crate) mod file_open;
#[rustfmt::skip]
#[path = "../../src/windows/file_manager/recycle.rs"]
pub mod recycle;
pub mod shell;
pub mod transfer;

pub fn recycle_file(path: &std::path::Path) -> anyhow::Result<()> {
    anyhow::ensure!(
        path.is_absolute() && path.file_name().is_some(),
        "不能移除根目录"
    );
    transfer::ordinary(path)?;
    recycle::delete(path)?;
    Ok(())
}
pub mod remote;

pub(crate) mod recycle_bin;

pub(crate) mod office;
pub(crate) mod basic_office;
mod xlsx;

pub(crate) mod pdf;

#[cfg(test)]
#[allow(dead_code)]
mod chat;
#[cfg(test)]
#[allow(dead_code)]
mod codex;

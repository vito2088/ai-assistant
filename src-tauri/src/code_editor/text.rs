use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{Read, Write};
use std::path::Path;
use std::sync::Mutex;

const MAX_BYTES: usize = 2 * 1024 * 1024;
const UTF8_BOM: &[u8] = b"\xef\xbb\xbf";
const TOO_LARGE: &str = "文件超过 2 MiB，无法在编辑器中打开或保存";
const CONFLICT: &str = "磁盘上的文件已更改。当前草稿已保留";
static SAVING: Mutex<()> = Mutex::new(());

#[derive(Clone, Copy, Deserialize, Serialize)]
pub(crate) enum Ending {
    Lf,
    Crlf,
    Cr,
}

impl Ending {
    fn detect(text: &str) -> Self {
        match text
            .find(['\r', '\n'])
            .map(|index| &text.as_bytes()[index..])
        {
            Some(rest) if rest.starts_with(b"\r\n") => Self::Crlf,
            Some(rest) if rest.starts_with(b"\r") => Self::Cr,
            _ => Self::Lf,
        }
    }

    fn separator(self) -> &'static str {
        match self {
            Self::Lf => "\n",
            Self::Crlf => "\r\n",
            Self::Cr => "\r",
        }
    }
}

#[derive(Serialize)]
pub(crate) struct Document {
    text: String,
    version: String,
    bom: bool,
    ending: Ending,
}

fn bytes(path: &Path) -> Result<Vec<u8>, String> {
    if !fs::metadata(path)
        .map_err(|error| error.to_string())?
        .is_file()
    {
        return Err("请选择文本文件".into());
    }
    let file = File::open(path).map_err(|error| error.to_string())?;
    let metadata = file.metadata().map_err(|error| error.to_string())?;
    if !metadata.is_file() {
        return Err("请选择文本文件".into());
    }
    if metadata.len() > MAX_BYTES as u64 {
        return Err(TOO_LARGE.into());
    }
    let mut content = Vec::with_capacity(metadata.len() as usize);
    file.take((MAX_BYTES + 1) as u64)
        .read_to_end(&mut content)
        .map_err(|error| error.to_string())?;
    if content.len() > MAX_BYTES {
        return Err(TOO_LARGE.into());
    }
    Ok(content)
}

fn version(bytes: &[u8]) -> String {
    let mut hash = DefaultHasher::new();
    bytes.hash(&mut hash);
    format!("{:016x}", hash.finish())
}

fn decode(bytes: &[u8]) -> Result<Document, String> {
    let text = bytes.strip_prefix(UTF8_BOM).unwrap_or(bytes);
    let text = std::str::from_utf8(text)
        .ok()
        .filter(|value| !value.contains('\0'))
        .ok_or("此文件不是受支持的 UTF-8 文本")?;
    Ok(Document {
        text: text.replace("\r\n", "\n").replace('\r', "\n"),
        version: version(bytes),
        bom: bytes.starts_with(UTF8_BOM),
        ending: Ending::detect(text),
    })
}

pub(super) fn read(path: &Path) -> Result<Document, String> {
    decode(&bytes(path)?)
}

pub(super) fn save(
    path: &Path,
    text: &str,
    expected: &str,
    ending: Ending,
) -> Result<String, String> {
    if text.len() > MAX_BYTES {
        return Err(TOO_LARGE.into());
    }
    if text.contains('\0') {
        return Err("此文件不是受支持的 UTF-8 文本".into());
    }
    let _guard = SAVING.lock().map_err(|error| error.to_string())?;
    let source = bytes(path)?;
    let metadata = fs::metadata(path).map_err(|error| error.to_string())?;
    if version(&source) != expected {
        return Err(CONFLICT.into());
    }
    if metadata.permissions().readonly() {
        return Err("文件为只读".into());
    }
    let original = decode(&source)?;
    let encoded = text
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .replace('\n', ending.separator());
    let mut content = Vec::new();
    if original.bom {
        content.extend(UTF8_BOM);
    }
    content.extend(encoded.as_bytes());
    if content.len() > MAX_BYTES {
        return Err(TOO_LARGE.into());
    }
    let parent = path.parent().ok_or("路径超出项目文件夹")?;
    let mut temp = tempfile::NamedTempFile::new_in(parent).map_err(|error| error.to_string())?;
    temp.write_all(&content)
        .map_err(|error| error.to_string())?;
    temp.as_file()
        .set_permissions(metadata.permissions())
        .map_err(|error| error.to_string())?;
    temp.as_file()
        .sync_all()
        .map_err(|error| error.to_string())?;
    if bytes(path)? != source {
        return Err(CONFLICT.into());
    }
    temp.persist(path)
        .map_err(|error| error.error.to_string())?;
    Ok(version(&content))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_bom_and_line_endings_across_saves() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.txt");
        fs::write(&path, b"\xef\xbb\xbfalpha\r\nbeta\r\n").unwrap();
        let file = read(&path).unwrap();
        assert_eq!(file.text, "alpha\nbeta\n");
        let saved = save(&path, "gamma\nbeta\n", &file.version, file.ending).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"\xef\xbb\xbfgamma\r\nbeta\r\n");
        assert_eq!(read(&path).unwrap().version, saved);
    }

    #[test]
    fn changed_or_non_text_files_are_not_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.txt");
        fs::write(&path, "before").unwrap();
        let file = read(&path).unwrap();
        fs::write(&path, "change").unwrap();
        assert_eq!(
            save(&path, "draft", &file.version, file.ending).unwrap_err(),
            CONFLICT
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), "change");
        fs::write(&path, [b'a', 0, b'b']).unwrap();
        assert!(read(&path).is_err());
        fs::write(&path, vec![b'a'; MAX_BYTES + 1]).unwrap();
        assert_eq!(read(&path).err().unwrap(), TOO_LARGE);
    }
}

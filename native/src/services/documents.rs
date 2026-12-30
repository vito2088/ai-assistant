use super::basic_office::Kind;
use anyhow::{Result, ensure};
use std::{
    io::{Read, Write},
    path::{Path, PathBuf},
};

const LIMIT: usize = 8 * 1024 * 1024;
#[path = "grid.rs"]
mod grid;

#[derive(Clone, Copy)]
enum Encoding {
    Grid(&'static str),
    Office(Kind),
    Utf8,
    Bom,
    Le,
    Be,
    Gbk,
}
impl Encoding {
    fn decode(data: &[u8]) -> Result<(Self, String)> {
        let (enc, text) = if data.starts_with(b"\xff\xfe") || data.starts_with(b"\xfe\xff") {
            ensure!(data.len() % 2 == 0, "UTF-16 字节不完整");
            let le = data[0] == 255;
            let words = data[2..]
                .chunks_exact(2)
                .map(|b| {
                    if le {
                        u16::from_le_bytes([b[0], b[1]])
                    } else {
                        u16::from_be_bytes([b[0], b[1]])
                    }
                })
                .collect::<Vec<_>>();
            (
                if le { Self::Le } else { Self::Be },
                String::from_utf16(&words)?,
            )
        } else if let Some(bytes) = data.strip_prefix(b"\xef\xbb\xbf") {
            (Self::Bom, std::str::from_utf8(bytes)?.to_string())
        } else if let Ok(text) = std::str::from_utf8(data) {
            (Self::Utf8, text.to_string())
        } else {
            let text = encoding_rs::GBK
                .decode_without_bom_handling_and_without_replacement(data)
                .ok_or_else(|| anyhow::anyhow!("无法识别文本编码"))?;
            ensure!(Self::Gbk.encode(&text)? == data, "GBK 无法无损往返");
            (Self::Gbk, text.into_owned())
        };
        ensure!(!text.contains('\0'), "不能编辑二进制数据");
        ensure!(text.len() <= 16 * 1024 * 1024, "文本超出编辑器传输上限");
        Ok((enc, text))
    }
    fn encode(self, text: &str) -> Result<Vec<u8>> {
        ensure!(!text.contains('\0'), "不能写入二进制数据");
        Ok(match self {
            Self::Grid(_) => anyhow::bail!("需要表格编码"),
            Self::Office(kind) => kind.encode(text)?,
            Self::Utf8 => text.as_bytes().to_vec(),
            Self::Bom => [b"\xef\xbb\xbf".as_slice(), text.as_bytes()].concat(),
            Self::Le => std::iter::once(0xfeff)
                .chain(text.encode_utf16())
                .flat_map(u16::to_le_bytes)
                .collect(),
            Self::Be => std::iter::once(0xfeff)
                .chain(text.encode_utf16())
                .flat_map(u16::to_be_bytes)
                .collect(),
            Self::Gbk => {
                let (data, _, loss) = encoding_rs::GBK.encode(text);
                ensure!(
                    !loss && encoding_rs::GBK.decode_without_bom_handling(&data).0 == text,
                    "GBK 无法无损保存部分字符"
                );
                data.into_owned()
            }
        })
    }
}

pub struct Document {
    pub drawing: bool,
    pub path: Option<PathBuf>,
    pub name: String,
    pub text: String,
    encoding: Encoding,
    ending: &'static str,
    original: Vec<u8>,
}

fn read(path: &Path) -> Result<Vec<u8>> {
    ensure!(path.is_file() && !path.is_symlink(), "请选择普通文件");
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take((LIMIT + 1) as u64)
        .read_to_end(&mut bytes)?;
    ensure!(bytes.len() <= LIMIT, "仅支持 8 MiB 以内的文本文件");
    Ok(bytes)
}

impl Document {
    pub fn preview(name: String, text: String) -> Self {
        Self {
            drawing: false,
            path: None,
            name,
            text,
            encoding: Encoding::Utf8,
            ending: "\n",
            original: vec![],
        }
    }
    pub fn open_grid(path: PathBuf) -> Result<Self> {
        let ext = path
            .extension()
            .and_then(|v| v.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        let kind = match ext.as_str() {
            "csv" => "csv",
            "tsv" => "tsv",
            "xls" => "xls",
            _ => return Self::open(path),
        };
        let original = read(&path)?;
        let text = grid::decode(&original, kind)?;
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        Ok(Self {
            drawing: false,
            path: Some(path),
            name,
            text,
            encoding: Encoding::Grid(kind),
            ending: "\n",
            original,
        })
    }
    pub fn grid_ext(&self) -> Option<&'static str> {
        match self.encoding {
            Encoding::Grid(k) => Some(k),
            Encoding::Office(Kind::Sheet) => Some("xlsx"),
            _ => None,
        }
    }
    pub fn open(path: PathBuf) -> Result<Self> {
        let original = read(&path)?;
        let (encoding, decoded) = if let Some(kind) = Kind::for_path(&path) {
            (
                Encoding::Office(kind),
                match kind {
                    Kind::Sheet => super::xlsx::decode(&original),
                    Kind::Word => kind.decode(&original),
                }
                .map_err(|_| anyhow::anyhow!("该文件请用系统应用编辑，避免丢失格式"))?,
            )
        } else {
            Encoding::decode(&original)?
        };
        let ending = match decoded.find(['\r', '\n']).map(|n| &decoded[n..]) {
            Some(s) if s.starts_with("\r\n") => "\r\n",
            Some(s) if s.starts_with('\r') => "\r",
            _ => "\n",
        };
        let text = decoded.replace("\r\n", "\n").replace('\r', "\n");
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        Ok(Self {
            drawing: false,
            path: Some(path),
            name,
            text,
            encoding,
            ending,
            original,
        })
    }
    pub fn encoding(&self) -> &'static str {
        match self.encoding {
            Encoding::Grid(k) => k,
            Encoding::Office(Kind::Word) => "DOCX",
            Encoding::Office(Kind::Sheet) => "XLSX",
            Encoding::Utf8 => "UTF-8",
            Encoding::Bom => "UTF-8 BOM",
            Encoding::Le => "UTF-16 LE",
            Encoding::Be => "UTF-16 BE",
            Encoding::Gbk => "GBK",
        }
    }
    pub fn line_ending(&self) -> &'static str {
        match self.ending {
            "\r\n" => "CRLF",
            "\r" => "CR",
            _ => "LF",
        }
    }
    pub fn save_sheet_as(&mut self, path: PathBuf, text: String) -> Result<()> {
        ensure!(
            self.grid_ext()
                .is_some_and(|k| path.extension().is_some_and(|v| v.eq_ignore_ascii_case(k))),
            "请保留原表格扩展名"
        );
        super::transfer::picker::new_target(&path)?;
        let bytes = if text == self.text {
            self.original.clone()
        } else if let Encoding::Grid(k) = self.encoding {
            grid::save(&self.original, k, &text)?
        } else {
            super::xlsx::save(&self.original, &text)?
        };
        ensure!(
            bytes.len() <= LIMIT && text.len() <= LIMIT,
            "工作簿超过 8 MiB"
        );
        let mut temp = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
        temp.write_all(&bytes)?;
        temp.as_file().sync_all()?;
        temp.persist_noclobber(&path)?;
        self.name = path.file_name().unwrap().to_string_lossy().into_owned();
        self.path = Some(path);
        self.original = bytes;
        self.text = text;
        Ok(())
    }
    pub fn save(&mut self, text: String) -> Result<()> {
        let path = self
            .path
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("预览只读"))?;
        let formatted = text.replace('\n', self.ending);
        let sheet = self.grid_ext().is_some();
        let bytes = if let Encoding::Grid(k) = self.encoding {
            grid::save(&self.original, k, &text)?
        } else if sheet {
            super::xlsx::save(&self.original, &formatted)?
        } else {
            self.encoding.encode(&formatted)?
        };
        ensure!(
            match self.encoding {
                Encoding::Office(Kind::Sheet) | Encoding::Grid(_) => true,
                Encoding::Office(kind) => kind.decode(&bytes)? == formatted,
                _ => Encoding::decode(&bytes)?.1 == formatted,
            },
            "重新打开将丢失字符"
        );
        ensure!(bytes.len() <= LIMIT, "文件超出文本限制");
        ensure!(
            read(path)? == self.original,
            "文件已被外部修改，已保留当前草稿"
        );
        if self.text != text {
            let mut temp = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
            temp.write_all(&bytes)?;
            temp.as_file().sync_all()?;
            ensure!(read(path)? == self.original, "文件已被外部修改");
            if sheet {
                let mut name = path.as_os_str().to_owned();
                name.push(".bak");
                let backup = PathBuf::from(name);
                if !backup.try_exists()? {
                    let mut copy = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
                    copy.write_all(&self.original)?;
                    copy.as_file().sync_all()?;
                    copy.persist_noclobber(backup)?;
                }
                ensure!(read(path)? == self.original, "文件已被外部修改");
            }
            temp.persist(path)?;
            self.original = bytes;
            self.text = text;
        }
        Ok(())
    }
}

#[test]
fn first_line_ending_survives_mixed_input_and_empty_save() -> Result<()> {
    let d = tempfile::tempdir()?;
    let path = d.path().join("mixed.txt");
    for (ending, label) in [("\n", "LF"), ("\r", "CR"), ("\r\n", "CRLF")] {
        std::fs::write(&path, format!("\u{feff}one{ending}two\r\nthree\n"))?;
        let mut doc = Document::open(path.clone())?;
        assert_eq!(doc.line_ending(), label);
        doc.save(String::new())?;
        doc.save("edited\nagain\n".into())?;
        assert_eq!(
            std::fs::read_to_string(&path)?,
            format!("\u{feff}edited{ending}again{ending}")
        );
    }
    Ok(())
}

#[test]
fn conflict_and_format() -> Result<()> {
    let d = tempfile::tempdir()?;
    let path = d.path().join("a.md");
    std::fs::write(&path, "\u{feff}text\r\n")?;
    let mut doc = Document::open(path.clone())?;
    doc.save("改\n".into())?;
    assert_eq!(std::fs::read_to_string(&path)?, "\u{feff}改\r\n");
    std::fs::write(&path, "external")?;
    assert!(doc.save("other".into()).is_err());
    assert_eq!(std::fs::read_to_string(&path)?, "external");
    assert!(
        Document::preview("preview".into(), "".into())
            .save("".into())
            .is_err()
    );
    Ok(())
}

#[test]
fn preserve_local_encodings() -> Result<()> {
    let d = tempfile::tempdir()?;
    let p = d.path().join("local.txt");
    for enc in [Encoding::Le, Encoding::Be, Encoding::Gbk, Encoding::Bom] {
        std::fs::write(&p, enc.encode("你好\r\n")?)?;
        let mut doc = Document::open(p.clone())?;
        assert_eq!(doc.text, "你好\n");
        doc.save("编辑\n".into())?;
        assert_eq!(std::fs::read(&p)?, enc.encode("编辑\r\n")?);
    }
    assert!(Encoding::Gbk.encode("😀").is_err());
    assert!(Encoding::decode(&[0, 1, 2]).is_err());
    assert!(Encoding::decode(&[255, 254, 1]).is_err());
    Ok(())
}

#[test]
fn large_unicode_document() -> Result<()> {
    let d = tempfile::tempdir()?;
    let path = d.path().join("large.txt");
    let text = "汉字🌊\n".repeat(120000);
    std::fs::write(&path, &text)?;
    let mut doc = Document::open(path.clone())?;
    doc.save(format!("{text}end"))?;
    assert_eq!(Document::open(path.clone())?.text, format!("{text}end"));
    assert!(doc.save("a".repeat(LIMIT + 1)).is_err());
    assert_eq!(std::fs::read_to_string(path)?, format!("{text}end"));
    Ok(())
}

#[test]
fn sheet_save_as_preserves_original_and_switches_target() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let first = dir.path().join("first.xlsx");
    let second = dir.path().join("second.xlsx");
    super::basic_office::create(&first)?;
    let original = std::fs::read(&first)?;
    let mut doc = Document::open(first.clone())?;
    let mut data: serde_json::Value = serde_json::from_str(&doc.text)?;
    data[0]["cells"]["A1"] = "未保存".into();
    let text = data.to_string();
    assert!(doc.save_sheet_as(first.clone(), text.clone()).is_err());
    assert_eq!(doc.path.as_ref(), Some(&first));
    doc.save_sheet_as(second.clone(), text.clone())?;
    assert_eq!(doc.path.as_ref(), Some(&second));
    assert!(Document::open(second.clone())?.text.contains("未保存"));
    doc.save(text.replace("未保存", "后续修改"))?;
    assert!(Document::open(second)?.text.contains("后续修改"));
    assert_eq!(std::fs::read(first)?, original);
    Ok(())
}

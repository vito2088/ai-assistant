use anyhow::{Context, Result, ensure};
use std::{
    io::{Cursor, Read, Write},
    path::Path,
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Kind {
    Word,
    Sheet,
}

impl Kind {
    pub fn for_path(path: &Path) -> Option<Self> {
        match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
            "docx" => Some(Self::Word),
            "xlsx" => Some(Self::Sheet),
            _ => None,
        }
    }
    fn part(self) -> &'static str {
        match self {
            Self::Word => "word/document.xml",
            Self::Sheet => "xl/worksheets/sheet1.xml",
        }
    }
    pub fn encode(self, text: &str) -> Result<Vec<u8>> {
        ensure!(
            text.len() <= 512 * 1024 && text.split('\n').count() <= 20000,
            "基础文档最多 512 KiB、20000 行"
        );
        ensure!(
            text.chars()
                .all(|c| matches!(c, '\t' | '\n')
                    || (c >= ' ' && !matches!(c, '\u{fffe}' | '\u{ffff}'))),
            "正文含不支持的控制字符"
        );
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        let mut add = |name: &str, xml: &str| -> Result<()> {
            zip.start_file(
                name,
                SimpleFileOptions::default()
                    .compression_method(zip::CompressionMethod::Stored)
                    .last_modified_time(zip::DateTime::default()),
            )?;
            zip.write_all(xml.as_bytes())?;
            Ok(())
        };
        let (target, main, extra) = match self {
            Self::Word => ("word/document.xml", "wordprocessingml.document", ""),
            Self::Sheet => (
                "xl/workbook.xml",
                "spreadsheetml.sheet",
                r#"<Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>"#,
            ),
        };
        add(
            "[Content_Types].xml",
            &format!(
                r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/{target}" ContentType="application/vnd.openxmlformats-officedocument.{main}.main+xml"/>{extra}</Types>"#
            ),
        )?;
        let rel = |kind: &str, path: &str| {
            format!(
                r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/{kind}" Target="{path}"/></Relationships>"#
            )
        };
        add("_rels/.rels", &rel("officeDocument", target))?;
        let mut xml = String::new();
        match self {
            Self::Word => {
                xml.push_str(r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>"#);
                for line in text.split('\n') {
                    xml.push_str("<w:p><w:r>");
                    for (i, part) in line.split('\t').enumerate() {
                        if i > 0 {
                            xml.push_str("<w:tab/>");
                        }
                        xml.push_str(r#"<w:t xml:space="preserve">"#);
                        xml.push_str(&quick_xml::escape::escape(part));
                        xml.push_str("</w:t>");
                    }
                    xml.push_str("</w:r></w:p>");
                    ensure!(xml.len() < 8 * 1024 * 1024, "文档结构过大");
                }
                xml.push_str("</w:body></w:document>");
            }
            Self::Sheet => {
                add(
                    target,
                    r#"<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Sheet1" sheetId="1" r:id="rId1"/></sheets></workbook>"#,
                )?;
                add(
                    "xl/_rels/workbook.xml.rels",
                    &rel("worksheet", "worksheets/sheet1.xml"),
                )?;
                xml.push_str(r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>"#);
                for (r, line) in text.split('\n').enumerate() {
                    ensure!(r < 300, "基础表格最多 300 行");
                    let row = r + 1;
                    xml.push_str(&format!(r#"<row r="{row}">"#));
                    for (c, value) in line.split('\t').enumerate() {
                        ensure!(
                            c < 60 && value.len() <= 4096,
                            "基础表格最多 60 列，每格最多 4096 字节"
                        );
                        let mut col = String::new();
                        if c >= 26 {
                            col.push((b'A' + (c / 26 - 1) as u8) as char);
                        }
                        col.push((b'A' + (c % 26) as u8) as char);
                        let value = quick_xml::escape::escape(value);
                        xml.push_str(&format!(r#"<c r="{col}{row}" t="inlineStr"><is><t xml:space="preserve">{value}</t></is></c>"#));
                    }
                    xml.push_str("</row>");
                }
                xml.push_str("</sheetData></worksheet>");
            }
        }
        add(self.part(), &xml)?;
        let data = zip.finish()?.into_inner();
        ensure!(data.len() <= 8 * 1024 * 1024, "文档结构过大");
        Ok(data)
    }

    // Never reconstruct third-party packages from a partial preview.
    pub fn decode(self, bytes: &[u8]) -> Result<String> {
        let mut archive = ZipArchive::new(Cursor::new(bytes))?;
        let mut xml = String::new();
        let file = archive.by_name(self.part())?;
        ensure!(
            file.compression() == zip::CompressionMethod::Stored && file.size() <= 8 * 1024 * 1024,
            "需要外部编辑"
        );
        file.take(8 * 1024 * 1024 + 1).read_to_string(&mut xml)?;
        let (row, tag) = match self {
            Self::Word => ("<w:p>", r#"<w:t xml:space="preserve">"#),
            Self::Sheet => ("<row ", r#"<t xml:space="preserve">"#),
        };
        let mut text = String::new();
        for (i, line) in xml.split(row).skip(1).enumerate() {
            if i > 0 {
                text.push('\n');
            }
            for (j, part) in line.split(tag).skip(1).enumerate() {
                if j > 0 {
                    text.push('\t');
                }
                let (raw, _) = part.split_once('<').context("无效内容")?;
                text.push_str(&quick_xml::escape::unescape(raw)?);
            }
        }
        ensure!(self.encode(&text)? == bytes, "需要外部编辑");
        Ok(text)
    }
}

pub(crate) fn create(path: &Path) -> Result<()> {
    create_with_text(path, "")
}
pub(crate) fn create_with_text(path: &Path, text: &str) -> Result<()> {
    if let Some(kind) = Kind::for_path(path) {
        let mut temp = tempfile::NamedTempFile::new_in(path.parent().context("目录不存在")?)?;
        temp.write_all(&kind.encode(text)?)?;
        temp.as_file().sync_all()?;
        temp.persist_noclobber(path)?;
    } else {
        ensure!(text.is_empty(), "副本格式不正确");
        std::fs::File::create_new(path)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::{
        documents::Document,
        office::{read_document, read_workbook},
    };
    #[test]
    fn create_save_reopen_and_protect_external_changes() -> Result<()> {
        let dir = tempfile::tempdir()?;
        for name in ["项目.DOCX", "计划.xlsx"] {
            let path = dir.path().join(name);
            create(&path)?;
            assert!(create(&path).is_err());
            let mut doc = Document::open(path.clone())?;
            if name.ends_with("docx") {
                assert_eq!(doc.text, "");
            }
            let value = "  甲&乙\t<数据>\n001\t=1+1\n\t";
            let value = if name.ends_with("xlsx") {
                r#"[{"name":"Sheet1","cells":{"A1":"  甲&乙","B1":"<数据>","A2":"001","B2":"=1+1"},"formulas":{},"merges":[]}]"#
            } else {
                value
            };
            doc.save(value.into())?;
            if name.ends_with("docx") {
                assert_eq!(Document::open(path.clone())?.text, value);
            }
            if name.ends_with("xlsx") {
                let book = read_workbook(&path, None)?;
                assert_eq!(book.rows[0][1], "<数据>");
                assert_eq!(book.rows[1][0], "001");
                assert_eq!(book.rows[1][1], "=1+1");
            } else {
                assert_eq!(read_document(&path)?.text, format!("{value}\n"));
            }
            let mut external = std::fs::read(&path)?;
            external.extend_from_slice(b"external change");
            std::fs::write(&path, &external)?;
            assert!(doc.save("new".into()).is_err());
            assert!(Document::open(path.clone()).is_err());
            assert_eq!(std::fs::read(path)?, external);
        }
        Ok(())
    }
    #[test]
    fn reject_invalid_or_oversized_data() {
        for text in ["\t".repeat(60), "\n".repeat(300), "x".repeat(4097)] {
            assert!(Kind::Sheet.encode(&text).is_err());
        }
        assert!(Kind::Word.encode("\u{1}").is_err());
        assert!(Kind::Word.decode(b"not an archive").is_err());
    }
}

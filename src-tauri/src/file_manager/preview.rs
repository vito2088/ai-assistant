use super::{filesystem, paths};
use calamine::{open_workbook_auto_from_rs, open_workbook_from_rs, Reader, Sheets};
use quick_xml::{events::Event, Reader as XmlReader};
use serde::Serialize;
use std::{
    fs::{self, File},
    io::{self, BufReader, Cursor, Read},
    path::Path,
};

const MIB: u64 = 1024 * 1024;
const TEXT_LIMIT: u64 = 2 * MIB;
const MEDIA_LIMIT: u64 = 64 * MIB;
const WORKBOOK_LIMIT: u64 = 32 * MIB;
const OFFICE_XML_LIMIT: u64 = 8 * MIB;
const OFFICE_TEXT_LIMIT: usize = 512 * 1024;
const ROW_LIMIT: usize = 300;
const COLUMN_LIMIT: usize = 60;

fn regular_file(path: &Path) -> io::Result<File> {
    if !fs::metadata(path)?.is_file() {
        return Err(io::Error::other("请选择要预览的文件"));
    }
    let file = File::open(path)?;
    if !file.metadata()?.is_file() {
        return Err(io::Error::other("请选择要预览的文件"));
    }
    Ok(file)
}

fn read_data(path: &Path, limit: u64, partial: bool) -> io::Result<Vec<u8>> {
    let file = regular_file(path)?;
    let size = file.metadata()?.len();
    if size > limit && !partial {
        return Err(io::Error::other("文件过大，请用系统应用打开"));
    }
    let mut data = Vec::with_capacity(size.min(limit + 1) as usize);
    file.take(limit + 1).read_to_end(&mut data)?;
    if data.len() as u64 > limit && !partial {
        return Err(io::Error::other("文件过大，请用系统应用打开"));
    }
    Ok(data)
}

#[tauri::command]
pub(crate) async fn files_preview_data(
    path: String,
    text: bool,
) -> Result<tauri::ipc::Response, String> {
    let path = paths::absolute(&path)?;
    let limit = if text { TEXT_LIMIT } else { MEDIA_LIMIT };
    filesystem(move || read_data(&path, limit, text))
        .await
        .map(tauri::ipc::Response::new)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WorkbookPreview {
    sheets: Vec<String>,
    rows: Vec<Vec<String>>,
    first_row: u32,
    first_column: u32,
    truncated: bool,
}

fn read_workbook(path: &Path, sheet: Option<usize>) -> io::Result<WorkbookPreview> {
    let data = read_data(path, WORKBOOK_LIMIT, false)?;
    if data.starts_with(b"PK") {
        let archive = zip::ZipArchive::new(Cursor::new(&data))?;
        if archive.len() > 10_000
            || archive
                .decompressed_size()
                .is_none_or(|size| size > 128 * MIB as u128)
        {
            return Err(io::Error::other("文件过大，请用系统应用打开"));
        }
    }
    let source = Cursor::new(data.as_slice());
    let extension = path
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let mut workbook = match extension.as_str() {
        "xls" => open_workbook_from_rs(source)
            .map(Sheets::Xls)
            .map_err(io::Error::other),
        "xlsx" | "xlsm" | "xlam" => open_workbook_from_rs(source)
            .map(Sheets::Xlsx)
            .map_err(io::Error::other),
        "xlsb" => open_workbook_from_rs(source)
            .map(Sheets::Xlsb)
            .map_err(io::Error::other),
        "ods" => open_workbook_from_rs(source)
            .map(Sheets::Ods)
            .map_err(io::Error::other),
        _ => open_workbook_auto_from_rs(source).map_err(io::Error::other),
    }?;
    let sheets = workbook.sheet_names().to_vec();
    let name = sheets
        .get(sheet.unwrap_or(0))
        .ok_or_else(|| io::Error::other("找不到工作表"))?;
    let range = workbook.worksheet_range(name).map_err(io::Error::other)?;
    let (first_row, first_column) = range.start().unwrap_or((0, 0));
    let (height, width) = range.get_size();
    let mut truncated = height > ROW_LIMIT || width > COLUMN_LIMIT;
    let mut bytes_left = TEXT_LIMIT as usize;
    let rows = range
        .rows()
        .take(ROW_LIMIT)
        .map(|row| {
            row.iter()
                .take(COLUMN_LIMIT)
                .map(|cell| {
                    let mut value = cell.to_string();
                    let limit = bytes_left.min(4096);
                    if value.len() > limit {
                        value.truncate(value.floor_char_boundary(limit));
                        truncated = true;
                    }
                    bytes_left -= value.len();
                    value
                })
                .collect()
        })
        .collect();
    Ok(WorkbookPreview {
        sheets,
        rows,
        first_row,
        first_column,
        truncated,
    })
}

#[tauri::command]
pub(crate) async fn files_preview_workbook(
    path: String,
    sheet: Option<usize>,
) -> Result<WorkbookPreview, String> {
    let path = paths::absolute(&path)?;
    filesystem(move || read_workbook(&path, sheet)).await
}

#[derive(Serialize)]
pub(crate) struct DocumentPreview {
    text: String,
    truncated: bool,
}

fn extract_text(xml: &[u8], open_document: bool) -> io::Result<DocumentPreview> {
    let mut reader = XmlReader::from_reader(xml);
    let mut text = String::new();
    let mut paragraph = false;
    let mut run = false;
    loop {
        match reader.read_event().map_err(io::Error::other)? {
            Event::Start(tag) => match tag.local_name().as_ref() {
                "p" | "h" => paragraph = true,
                "t" => run = true,
                _ => {}
            },
            Event::End(tag) => match tag.local_name().as_ref() {
                "p" | "h" => {
                    paragraph = false;
                    text.push('\n');
                }
                "t" => run = false,
                _ => {}
            },
            Event::Empty(tag) if paragraph => match tag.local_name().as_ref() {
                "tab" => text.push('\t'),
                "br" | "line-break" | "p" => text.push('\n'),
                "s" if open_document => text.push(' '),
                _ => {}
            },
            Event::Text(value) if if open_document { paragraph } else { run } => {
                text.push_str(&value.xml10_content());
            }
            Event::GeneralRef(value) if if open_document { paragraph } else { run } => {
                let entity = format!("&{};", value.as_ref());
                text.push_str(&quick_xml::escape::unescape(&entity).map_err(io::Error::other)?);
            }
            Event::Eof => {
                return Ok(DocumentPreview {
                    text,
                    truncated: false,
                })
            }
            _ => {}
        }
        if text.len() > OFFICE_TEXT_LIMIT {
            text.truncate(text.floor_char_boundary(OFFICE_TEXT_LIMIT));
            return Ok(DocumentPreview {
                text,
                truncated: true,
            });
        }
    }
}

fn read_document(path: &Path) -> io::Result<DocumentPreview> {
    let file = regular_file(path)?;
    if file.metadata()?.len() > MEDIA_LIMIT {
        return Err(io::Error::other("文件过大，请用系统应用打开"));
    }
    let mut archive = zip::ZipArchive::new(BufReader::new(file))?;
    let odt = path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("odt"));
    let mut xml = Vec::new();
    archive
        .by_name(if odt {
            "content.xml"
        } else {
            "word/document.xml"
        })?
        .take(OFFICE_XML_LIMIT + 1)
        .read_to_end(&mut xml)?;
    if xml.len() as u64 > OFFICE_XML_LIMIT {
        return Err(io::Error::other("文件过大，请用系统应用打开"));
    }
    extract_text(&xml, odt)
}

#[tauri::command]
pub(crate) async fn files_preview_document(path: String) -> Result<DocumentPreview, String> {
    let path = paths::absolute(&path)?;
    filesystem(move || read_document(&path)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::{write::SimpleFileOptions, ZipWriter};

    fn fixture(path: &Path, files: &[(&str, &str)]) {
        let mut zip = ZipWriter::new(File::create(path).unwrap());
        for &(name, contents) in files {
            zip.start_file(name, SimpleFileOptions::default()).unwrap();
            zip.write_all(contents.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
    }

    #[test]
    fn workbook_preview_keeps_sheet_names_positions_and_cached_values() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("workbook.xlsx");
        fixture(
            &path,
            &[
                (
                    "_rels/.rels",
                    r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#,
                ),
                (
                    "xl/workbook.xml",
                    r#"<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="First" sheetId="1" r:id="rId1"/><sheet name="Second" sheetId="2" r:id="rId2"/></sheets></workbook>"#,
                ),
                (
                    "xl/_rels/workbook.xml.rels",
                    r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet2.xml"/></Relationships>"#,
                ),
                (
                    "xl/worksheets/sheet1.xml",
                    r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>标题</t></is></c></row></sheetData></worksheet>"#,
                ),
                (
                    "xl/worksheets/sheet2.xml",
                    r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="3"><c r="B3"><f>6*7</f><v>42</v></c></row></sheetData></worksheet>"#,
                ),
            ],
        );
        let first = read_workbook(&path, None).unwrap();
        assert_eq!(first.sheets, ["First", "Second"]);
        assert_eq!(first.rows, [["标题"]]);
        let second = read_workbook(&path, Some(1)).unwrap();
        assert_eq!((second.first_row, second.first_column), (2, 1));
        assert_eq!(second.rows, [["42"]]);
    }

    #[test]
    fn word_preview_extracts_text_without_interpreting_it_as_markup() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("document.docx");
        fixture(
            &path,
            &[(
                "word/document.xml",
                r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>&lt;标题&gt; &amp; 数据</w:t><w:tab/><w:t>更多</w:t></w:r></w:p></w:body></w:document>"#,
            )],
        );
        let preview = read_document(&path).unwrap();
        assert_eq!(preview.text, "<标题> & 数据\t更多\n");
        assert!(!preview.truncated);
    }

    #[test]
    fn only_text_preview_takes_a_prefix_of_an_oversized_file() {
        let file = tempfile::NamedTempFile::new().unwrap();
        fs::write(file.path(), b"123456").unwrap();
        assert_eq!(read_data(file.path(), 4, true).unwrap(), b"12345");
        assert!(read_data(file.path(), 4, false).is_err());
    }
}

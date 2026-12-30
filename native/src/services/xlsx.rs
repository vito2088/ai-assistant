//! Preserve the package and patch only changed cells.
use anyhow::{Context, Result, ensure};
use roxmltree::{Document, Node};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap},
    io::{Cursor, Read, Write},
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};
type Archive<'a> = ZipArchive<Cursor<&'a [u8]>>;
#[derive(Serialize, Deserialize, PartialEq, Debug, Default)]
struct Sheet {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    literals: BTreeMap<String, bool>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    widths: BTreeMap<usize, u32>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    heights: BTreeMap<usize, u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    default_width: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    default_height: Option<u32>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    formats: BTreeMap<String, styles::Format>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    base: styles::Format,
    name: String,
    cells: BTreeMap<String, String>,
    formulas: BTreeMap<String, String>,
    merges: Vec<String>,
}
#[path = "xlsx_styles.rs"]
mod styles;
fn xml(zip: &mut Archive, name: &str) -> Result<String> {
    let mut s = String::new();
    zip.by_name(name)?.take(33554433).read_to_string(&mut s)?;
    ensure!(s.len() <= 33554432, "工作表过大");
    Ok(s)
}
fn rich(n: Node) -> String {
    n.descendants()
        .filter(|t| t.has_tag_name("t") && !t.ancestors().any(|a| a.has_tag_name("rPh")))
        .filter_map(|t| t.text())
        .collect()
}
fn coord(a: &str) -> Result<(usize, usize)> {
    let i = a.find(|c: char| c.is_ascii_digit()).context("无效单元格")?;
    ensure!((1..=3).contains(&i), "列号错误");
    let mut x = 0;
    for b in a[..i].bytes() {
        ensure!(b.is_ascii_uppercase(), "列号错误");
        x = x * 26 + usize::from(b - 64);
    }
    let y = a[i..].parse()?;
    ensure!((1..=1048576).contains(&y) && x <= 16384, "超出表格范围");
    Ok((y, x))
}
fn data<'a, 'b>(root: Node<'a, 'b>) -> Result<Node<'a, 'b>> {
    root.children()
        .find(|n| n.has_tag_name("sheetData"))
        .context("缺少表格")
}
// Editor geometry is in CSS pixels. Excel stores row heights in points and
// column widths in units of the normal font's maximum digit width.
fn pixels(n: Node, key: &str, factor: f64) -> Option<u32> {
    let value = n.attribute(key)?.parse::<f64>().ok()?;
    (value.is_finite() && value > 0.).then(|| (value * factor).round() as u32)
}
fn col_range(n: Node) -> Result<(usize, usize)> {
    let first = n.attribute("min").context("缺少列范围")?.parse()?;
    let last = n.attribute("max").context("缺少列范围")?.parse()?;
    ensure!(first >= 1 && last >= first && last <= 16384, "无效列范围");
    Ok((first, last))
}
fn column_edits(root: Node, old: &Sheet, new: &Sheet, edits: &mut Edits) -> Result<()> {
    if old.widths == new.widths {
        return Ok(());
    }
    let mut widths = BTreeMap::new();
    for &i in old.widths.keys().chain(new.widths.keys()) {
        if old.widths.get(&i) != new.widths.get(&i) {
            let w = new.widths.get(&i).copied();
            ensure!(
                (1..=16384).contains(&i) && w.is_none_or(|v| (20..=1785).contains(&v)),
                "列宽超出范围"
            );
            widths.insert(i, w);
        }
    }
    let group = root.children().find(|n| n.has_tag_name("cols"));
    let mut body = String::new();
    let make = |first: usize, last: usize, attrs: &str, w: Option<u32>| {
        let size = w
            .map(|v| format!(r#" width="{}" customWidth="1""#, v as f64 / 7.))
            .unwrap_or_default();
        format!(r#"<col min="{first}" max="{last}"{attrs}{size}/>"#)
    };
    let mut changes = widths.into_iter().peekable();
    let src = root.document().input_text();
    let mut previous = 0;
    for n in group
        .into_iter()
        .flat_map(|n| n.children())
        .filter(Node::is_element)
    {
        ensure!(
            n.has_tag_name("col") && !n.children().any(|c| c.is_element()),
            "不支持该列设置"
        );
        let (first, last) = col_range(n)?;
        ensure!(first > previous, "列范围重叠");
        previous = last;
        while changes.peek().is_some_and(|(i, _)| *i < first) {
            let (i, w) = changes.next().unwrap();
            if w.is_some() {
                body.push_str(&make(i, i, "", w));
            }
        }
        if changes.peek().is_none_or(|(i, _)| *i > last) {
            body.push_str(&src[n.range()]);
            continue;
        }
        // Split a shared definition only where a column actually changed.
        let mut attrs = String::new();
        let mut original = String::new();
        for a in n.attributes() {
            if matches!(a.name(), "min" | "max") {
                continue;
            }
            let pair = format!(" {}", &src[a.range()]);
            original.push_str(&pair);
            if !matches!(a.name(), "width" | "customWidth" | "bestFit") {
                attrs.push_str(&pair);
            }
        }
        let mut start = first;
        while changes.peek().is_some_and(|(i, _)| *i <= last) {
            let (i, w) = changes.next().unwrap();
            if start < i {
                body.push_str(&make(start, i - 1, &original, None));
            }
            if w.is_some() || !attrs.is_empty() {
                body.push_str(&make(i, i, &attrs, w));
            }
            start = i + 1;
        }
        if start <= last {
            body.push_str(&make(start, last, &original, None));
        }
    }
    for (i, w) in changes {
        if w.is_some() {
            body.push_str(&make(i, i, "", w));
        }
    }
    let pos = data(root)?.range().start;
    let value = if body.is_empty() {
        String::new()
    } else {
        format!("<cols>{body}</cols>")
    };
    edits.push((group.map(|n| n.range()).unwrap_or(pos..pos), value));
    Ok(())
}
fn read_sheet(
    name: String,
    src: &str,
    strings: &[String],
    formats: &[styles::Format],
) -> Result<Sheet> {
    let doc = Document::parse(src)?;
    let root = doc.root_element();
    ensure!(
        src[root.range()].starts_with("<worksheet")
            && !root.children().any(|n| n.has_tag_name("sheetProtection")),
        "受保护或不支持的工作表"
    );
    let mut s = Sheet {
        name,
        ..Default::default()
    };
    for m in root.descendants().filter(|n| n.has_tag_name("mergeCell")) {
        let range = m.attribute("ref").context("缺少范围")?;
        let (a, b) = range.split_once(':').context("无效范围")?;
        coord(a)?;
        coord(b)?;
        s.merges.push(range.into());
    }
    if let Some(n) = root.children().find(|n| n.has_tag_name("sheetFormatPr")) {
        s.default_height = pixels(n, "defaultRowHeight", 4. / 3.);
        s.default_width = pixels(n, "defaultColWidth", 7.);
    }
    for group in root.children().filter(|n| n.has_tag_name("cols")) {
        for n in group.children().filter(|n| n.has_tag_name("col")) {
            if let Some(w) = pixels(n, "width", 7.) {
                let (first, last) = col_range(n)?;
                for i in first..=last {
                    s.widths.insert(i, w);
                }
            }
        }
    }
    s.base = formats.first().cloned().unwrap_or_default();
    let mut last = 0;
    let mut size = 0;
    for row in data(root)?.children().filter(|n| n.has_tag_name("row")) {
        let r = row.attribute("r").context("缺少行号")?.parse::<usize>()?;
        ensure!(r > last, "行序异常");
        last = r;
        if let Some(h) = pixels(row, "ht", 4. / 3.) {
            s.heights.insert(r, h);
        }
        let mut prev = 0;
        for c in row.children().filter(|n| n.has_tag_name("c")) {
            let a = c.attribute("r").context("缺少坐标")?;
            let (y, x) = coord(a)?;
            ensure!(y == r && x > prev, "列序异常");
            prev = x;
            if let Some(f) = c
                .attribute("s")
                .and_then(|s| s.parse::<usize>().ok())
                .and_then(|i| formats.get(i))
                && *f != s.base
            {
                s.formats.insert(a.into(), f.clone());
            }
            let raw = c
                .children()
                .find(|n| n.has_tag_name("v"))
                .and_then(|n| n.text())
                .unwrap_or("");
            let v = match c.attribute("t") {
                Some("s") => strings
                    .get(raw.parse::<usize>()?)
                    .context("无效字符串")?
                    .clone(),
                Some("inlineStr") => rich(c),
                Some("b") => if raw == "1" { "TRUE" } else { "FALSE" }.into(),
                _ => raw.into(),
            };
            if matches!(c.attribute("t"), Some("s" | "inlineStr" | "str")) && numeric(&v) {
                s.literals.insert(a.into(), true);
            }
            if let Some(f) = c.children().find(|n| n.has_tag_name("f")) {
                s.formulas
                    .insert(a.into(), format!("={}", f.text().unwrap_or("共享公式")));
            }
            size += v.len() + a.len() + 6;
            ensure!(size <= 8388608, "工作表过大");
            if !v.is_empty() {
                s.cells.insert(a.into(), v);
            }
        }
    }
    Ok(s)
}
fn load<'a>(bytes: &'a [u8]) -> Result<(Archive<'a>, Vec<String>, Vec<Sheet>)> {
    ensure!(
        bytes
            .windows(4)
            .rposition(|w| w == b"PK\x05\x06")
            .is_some_and(|i| i + 22 <= bytes.len()
                && i + 22 + u16::from_le_bytes([bytes[i + 20], bytes[i + 21]]) as usize
                    == bytes.len()),
        "文件尾异常"
    );
    let mut zip = ZipArchive::new(Cursor::new(bytes))?;
    let mut total = 0u64;
    for i in 0..zip.len() {
        let f = zip.by_index(i)?;
        total = total.saturating_add(f.size());
        ensure!(
            total <= 134217728 && !f.name()?.starts_with("_xmlsignatures/"),
            "已签名或文件过大"
        );
    }
    let mut strings = vec![];
    if zip
        .file_names()
        .flatten()
        .any(|n| n == "xl/sharedStrings.xml")
    {
        let src = xml(&mut zip, "xl/sharedStrings.xml")?;
        strings = Document::parse(&src)?
            .root_element()
            .children()
            .filter(|n| n.has_tag_name("si"))
            .map(rich)
            .collect();
    }
    let book = xml(&mut zip, "xl/workbook.xml")?;
    let rel = xml(&mut zip, "xl/_rels/workbook.xml.rels")?;
    let links = Document::parse(&rel)?;
    let formats = if zip.file_names().flatten().any(|n| n == "xl/styles.xml") {
        styles::formats(&xml(&mut zip, "xl/styles.xml")?)?
    } else {
        vec![]
    };
    let mut paths = vec![];
    let mut sheets = vec![];
    for sheet in Document::parse(&book)?.descendants().filter(|n| {
        n.has_tag_name("sheet") && n.attribute("state").unwrap_or("visible") == "visible"
    }) {
        let id = sheet
            .attributes()
            .find(|a| a.name() == "id")
            .context("缺少关系")?
            .value();
        let link = links
            .descendants()
            .find(|n| n.attribute("Id") == Some(id))
            .context("缺少工作表")?;
        let target = link.attribute("Target").context("缺少路径")?;
        let path = if let Some(p) = target.strip_prefix('/') {
            p.to_owned()
        } else {
            format!("xl/{target}")
        };
        ensure!(
            path.starts_with("xl/worksheets/") && !paths.contains(&path),
            "无法编辑"
        );
        sheets.push(read_sheet(
            sheet.attribute("name").context("缺少表名")?.into(),
            &xml(&mut zip, &path)?,
            &strings,
            &formats,
        )?);
        paths.push(path);
    }
    ensure!(!sheets.is_empty(), "没有工作表");
    Ok((zip, paths, sheets))
}
pub fn decode(bytes: &[u8]) -> Result<String> {
    let s = serde_json::to_string(&load(bytes)?.2)?;
    ensure!(s.len() <= 8388608, "工作簿过大");
    Ok(s)
}

type Edits = Vec<(std::ops::Range<usize>, String)>;
fn insert(src: &str, node: Node, tag: &str, body: String, edits: &mut Edits) -> Result<()> {
    let end = node.range().end;
    if src[..end].ends_with("/>") {
        edits.push((end - 2..end, format!(">{body}</{tag}>")));
    } else {
        let at = node
            .children()
            .find(|n| n.has_tag_name("extLst"))
            .map(|n| n.range().start)
            .unwrap_or(src[..end].rfind("</").context("标签错误")?);
        edits.push((at..at, body));
    }
    Ok(())
}
fn numeric(v: &str) -> bool {
    v.parse::<f64>().is_ok_and(|n| n.is_finite())
        && v.bytes().filter(u8::is_ascii_digit).count() <= 15
        && !(v.trim_start_matches('-').starts_with('0')
            && v.trim_start_matches('-').len() > 1
            && !v.contains('.'))
}
fn cell(a: &str, v: &str, old: Option<Node>, literal: bool) -> Result<String> {
    ensure!(
        v.encode_utf16().count() <= 32767
            && v.chars().all(|c| c >= ' ' || matches!(c, '\n' | '\t')),
        "单元格内容无效"
    );
    let style = old
        .and_then(|n| n.attribute("s"))
        .map(|s| s.parse::<usize>())
        .transpose()?
        .map(|s| format!(" s=\"{s}\""))
        .unwrap_or_default();
    if let Some(n) = old {
        ensure!(
            n.attributes().all(|a| matches!(a.name(), "r" | "t" | "s"))
                && n.children()
                    .filter(|n| n.is_element())
                    .all(|n| matches!(n.tag_name().name(), "v" | "is")),
            "{a} 包含特殊数据，无法修改"
        );
    }
    let start = format!("<c r=\"{a}\"{style}");
    if v.is_empty() {
        return Ok(format!("{start}/>"));
    }
    let numeric = !literal && numeric(v);
    if numeric {
        return Ok(format!("{start}><v>{v}</v></c>"));
    }
    Ok(format!(
        "{start} t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>",
        quick_xml::escape::escape(v)
    ))
}
fn patch(src: &str, old: &Sheet, new: &Sheet, styles: &mut styles::Styles) -> Result<String> {
    ensure!(
        old.name == new.name && old.formulas == new.formulas,
        "工作表结构已改变"
    );
    let mut changes = BTreeMap::<usize, BTreeMap<usize, (&str, &str)>>::new();
    for a in old
        .cells
        .keys()
        .chain(new.cells.keys())
        .chain(old.formats.keys())
        .chain(new.formats.keys())
    {
        if old.cells.get(a) == new.cells.get(a) && old.formats.get(a) == new.formats.get(a) {
            continue;
        }
        ensure!(
            old.cells.get(a) == new.cells.get(a) || !old.formulas.contains_key(a),
            "{a} 是公式单元格"
        );
        let (r, c) = coord(a)?;
        changes
            .entry(r)
            .or_default()
            .insert(c, (a, new.cells.get(a).map_or("", String::as_str)));
    }
    let doc = Document::parse(src)?;
    let root = doc.root_element();
    let table = data(root)?;
    let mut edits = vec![];
    column_edits(root, old, new, &mut edits)?;
    for &r in old.heights.keys().chain(new.heights.keys()) {
        if old.heights.get(&r) != new.heights.get(&r) {
            changes.entry(r).or_default();
        }
    }
    if old.merges != new.merges {
        let mut ranges = Vec::new();
        let mut body = String::new();
        for reference in &new.merges {
            let (a, b) = reference.split_once(':').context("无效合并区域")?;
            let ((top, left), (bottom, right)) = (coord(a)?, coord(b)?);
            ensure!(top <= bottom && left <= right && a != b, "无效合并区域");
            let added = !old.merges.contains(reference);
            for &(t, l, b, r, fresh) in &ranges {
                if added || fresh {
                    ensure!(
                        bottom < t || top > b || right < l || left > r,
                        "合并区域重叠"
                    );
                }
            }
            if added {
                ensure!(
                    (bottom - top + 1) * (right - left + 1) <= 20000,
                    "合并范围过大"
                );
                for key in new.cells.keys().chain(new.formulas.keys()) {
                    let (y, x) = coord(key)?;
                    ensure!(
                        key == a || y < top || y > bottom || x < left || x > right,
                        "合并会隐藏 {key} 的内容"
                    );
                }
            }
            ranges.push((top, left, bottom, right, added));
            body.push_str(&format!(r#"<mergeCell ref="{reference}"/>"#));
        }
        let value = if body.is_empty() {
            String::new()
        } else {
            format!(
                r#"<mergeCells count="{}">{body}</mergeCells>"#,
                new.merges.len()
            )
        };
        if let Some(n) = root.children().find(|n| n.has_tag_name("mergeCells")) {
            edits.push((n.range(), value));
        } else {
            // ECMA-376 orders merges after filters, sort state and custom views.
            let mut pos = table.range().end;
            for n in table.next_siblings().skip(1).filter(Node::is_element) {
                if !matches!(
                    n.tag_name().name(),
                    "sheetCalcPr"
                        | "sheetProtection"
                        | "protectedRanges"
                        | "scenarios"
                        | "autoFilter"
                        | "sortState"
                        | "dataConsolidate"
                        | "customSheetViews"
                ) {
                    break;
                }
                pos = n.range().end;
            }
            edits.push((pos..pos, value));
        }
    }
    // Used range and row spans are optional hints and can become stale after insertion.
    if let Some(d) = root.children().find(|n| n.has_tag_name("dimension")) {
        edits.push((d.range(), String::new()));
    }
    let mut appended = String::new();
    let mut rows = table
        .children()
        .filter(|n| n.has_tag_name("row"))
        .peekable();
    for (r, cols) in changes {
        let row_num = |n: &Node| {
            n.attribute("r")
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or(0)
        };
        while rows.peek().is_some_and(|n| row_num(n) < r) {
            rows.next();
        }
        let row = rows.peek().copied().filter(|n| row_num(n) == r);
        let mut cells = row
            .into_iter()
            .flat_map(|n| n.children())
            .filter(|n| n.has_tag_name("c"))
            .peekable();
        let mut tail = String::new();
        for (x, (a, v)) in cols {
            let mut render = |node: Option<Node>| -> Result<String> {
                let mut value = if old.cells.get(a) == new.cells.get(a) && node.is_some() {
                    src[node.unwrap().range()].to_owned()
                } else {
                    cell(a, v, node, new.literals.contains_key(a))?
                };
                if old.formats.get(a) != new.formats.get(a) {
                    let base = node.and_then(|n| n.attribute("s")).unwrap_or("0").parse()?;
                    let idx = styles.update(
                        base,
                        old.formats.get(a).unwrap_or(&old.base),
                        new.formats.get(a).unwrap_or(&new.base),
                    )?;
                    let doc = Document::parse(&value)?;
                    if let Some(attr) = doc.root_element().attribute_node("s") {
                        value.replace_range(attr.range(), &format!("s=\"{idx}\""));
                    } else {
                        value.insert_str(2, &format!(" s=\"{idx}\""));
                    }
                }
                Ok(value)
            };
            while let Some(n) = cells.peek() {
                if coord(n.attribute("r").context("缺少坐标")?)?.1 >= x {
                    break;
                }
                cells.next();
            }
            if let Some(n) = cells.peek() {
                let range = n.range();
                if n.attribute("r") == Some(a) {
                    edits.push((range, render(Some(*n))?));
                } else {
                    edits.push((range.start..range.start, render(None)?));
                }
            } else {
                tail.push_str(&render(None)?);
            }
        }
        let resized = old.heights.get(&r) != new.heights.get(&r);
        let mut height = String::new();
        if resized {
            if let Some(h) = new.heights.get(&r) {
                ensure!(
                    (1..=1048576).contains(&r) && (16..=545).contains(h),
                    "行高超出范围"
                );
                height = format!(r#" ht="{}" customHeight="1""#, *h as f64 * 0.75);
            }
            if let Some(n) = row {
                let at = n.range().start + 4;
                ensure!(src[n.range()].starts_with("<row"), "不支持该行设置");
                edits.push((at..at, height.clone()));
                for a in n
                    .attributes()
                    .filter(|a| matches!(a.name(), "ht" | "customHeight"))
                {
                    edits.push((a.range(), String::new()));
                }
            }
        }
        if tail.is_empty() && (row.is_some() || height.is_empty()) {
            continue;
        }
        if let Some(n) = row {
            insert(src, n, "row", tail, &mut edits)?;
        } else {
            let body = format!("<row r=\"{r}\"{height}>{tail}</row>");
            if let Some(next) = rows.peek() {
                let p = next.range().start;
                edits.push((p..p, body));
            } else {
                appended.push_str(&body);
            }
        }
    }
    if !appended.is_empty() {
        insert(src, table, "sheetData", appended, &mut edits)?;
    }
    edits.sort_by_key(|e| e.0.start);
    let mut out = String::new();
    let mut pos = 0;
    for (range, s) in edits {
        ensure!(pos <= range.start, "修改范围重叠");
        out.push_str(&src[pos..range.start]);
        out.push_str(&s);
        pos = range.end;
    }
    out.push_str(&src[pos..]);
    Ok(out)
}
pub fn save(bytes: &[u8], text: &str) -> Result<Vec<u8>> {
    let new: Vec<Sheet> = serde_json::from_str(text)?;
    let (mut zip, paths, old) = load(bytes)?;
    ensure!(new.len() == old.len(), "工作表数量改变");
    let mut parts = HashMap::new();
    let src = if zip.file_names().flatten().any(|n| n == "xl/styles.xml") {
        Some(xml(&mut zip, "xl/styles.xml")?)
    } else {
        None
    };
    let mut styles = styles::Styles::open(src)?;
    for ((path, before), after) in paths.into_iter().zip(old).zip(&new) {
        if before != *after {
            let src = xml(&mut zip, &path)?;
            parts.insert(path, patch(&src, &before, after, &mut styles)?);
        }
    }
    styles.finish(&mut zip, &mut parts)?;
    let mut out = ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..zip.len() {
        let f = zip.by_index(i)?;
        if let Some(src) = parts.remove(f.name()?.as_ref()) {
            out.start_file(
                f.name()?,
                SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated),
            )?;
            out.write_all(src.as_bytes())?;
        } else {
            out.raw_copy_file(f)?;
        }
    }
    for (name, data) in parts {
        out.start_file(
            name,
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated),
        )?;
        out.write_all(data.as_bytes())?;
    }
    let result = out.finish()?.into_inner();
    ensure!(load(&result)?.2 == new, "保存校验失败");
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::documents::Document as FileDoc;

    #[test]
    fn sizes_survive_cell_changes_and_reset() -> Result<()> {
        let bytes = crate::services::basic_office::Kind::Sheet.encode("A")?;
        let mut sheets = load(&bytes)?.2;
        sheets[0].widths.insert(2, 163);
        sheets[0].heights.insert(1, 45);
        sheets[0].heights.insert(500, 88);
        sheets[0].cells.insert("C1".into(), "B".into());
        let saved = save(&bytes, &serde_json::to_string(&sheets)?)?;
        assert_eq!(load(&saved)?.2, sheets);
        sheets[0].widths.clear();
        sheets[0].heights.clear();
        save(&saved, &serde_json::to_string(&sheets)?)?;
        let src = r#"<worksheet><cols><col min="1" max="3" width="10" style="4"/></cols><sheetData><row r="1" ht="15" s="7"/></sheetData></worksheet>"#;
        let old = read_sheet("A".into(), src, &[], &[])?;
        assert_eq!(old.heights[&1], 20);
        let mut changed = read_sheet("A".into(), src, &[], &[])?;
        changed.widths.insert(2, 140);
        changed.heights.insert(1, 50);
        let xml = patch(src, &old, &changed, &mut styles::Styles::open(None)?)?;
        assert_eq!(xml.matches(r#"style="4""#).count(), 3);
        assert!(xml.contains(r#"s="7""#));
        assert_eq!(read_sheet("A".into(), &xml, &[], &[])?, changed);
        Ok(())
    }
    #[test]
    fn number_formats_preserve_values_and_text() -> Result<()> {
        let bytes = crate::services::basic_office::Kind::Sheet.encode("123")?;
        let mut book = load(&bytes)?.2;
        assert_eq!(book[0].literals.get("A1"), Some(&true));
        for (a, code) in [
            ("B1", "0.00%"),
            ("C1", "\"¥\"#,##0.00"),
            ("D1", "#,##0.000"),
        ] {
            book[0].cells.insert(a.into(), "0.125".into());
            book[0].formats.insert(
                a.into(),
                styles::Format::from([("number".into(), code.into())]),
            );
        }
        let saved = save(&bytes, &serde_json::to_string(&book)?)?;
        let (mut zip, _, reopened) = load(&saved)?;
        assert_eq!(reopened, book);
        let style = xml(&mut zip, "xl/styles.xml")?;
        assert!(style.contains(r#"numFmtId="10""#));
        assert!(style.contains(r#"<numFmts count="2">"#));
        assert_eq!(
            xml(&mut zip, "xl/worksheets/sheet1.xml")?
                .matches("<v>0.125</v>")
                .count(),
            3
        );
        book[0]
            .formats
            .get_mut("B1")
            .unwrap()
            .insert("number".into(), "0.000%".into());
        book[0].formats.remove("C1");
        save(&saved, &serde_json::to_string(&book)?)?;
        Ok(())
    }
    #[test]
    fn styles_survive_save_and_reopen() -> Result<()> {
        let bytes = crate::services::basic_office::Kind::Sheet.encode("测试\t42")?;
        let mut sheets = load(&bytes)?.2;
        let format = styles::Format::from([
            ("b".into(), "1".into()),
            ("edges".into(), "ltrb".into()),
            ("name".into(), "微软雅黑".into()),
            ("sz".into(), "14".into()),
            ("color".into(), "#123456".into()),
            ("fill".into(), "#ffdd99".into()),
            ("horizontal".into(), "center".into()),
        ]);
        sheets[0].merges.push("A1:B1".into());
        assert!(save(&bytes, &serde_json::to_string(&sheets)?).is_err());
        sheets[0].merges[0] = "A2:C2".into();
        sheets[0].formats.insert("A1".into(), format.clone());
        sheets[0].formats.insert("D301".into(), format);
        let result = save(&bytes, &serde_json::to_string(&sheets)?)?;
        assert_eq!(load(&result)?.2, sheets);
        sheets[0].merges.clear();
        sheets[0].formats.remove("A1");
        sheets[0].cells.insert("D301".into(), "新增".into());
        let result = save(&result, &serde_json::to_string(&sheets)?)?;
        assert_eq!(load(&result)?.2, sheets);
        Ok(())
    }
    #[test]
    fn external_workbook_roundtrip() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("外部.xlsx");
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        let untouched = r#"<worksheet><sheetData><row r="5"><c r="C5"><v>42</v></c></row></sheetData></worksheet>"#;
        for (name, part) in [
            (
                "xl/workbook.xml",
                r#"<workbook xmlns:r="urn:r"><sheets><sheet name="原始" r:id="a"/><sheet name="统计" r:id="b"/></sheets></workbook>"#,
            ),
            (
                "xl/_rels/workbook.xml.rels",
                r#"<Relationships><Relationship Id="a" Target="/xl/worksheets/custom.xml"/><Relationship Id="b" Target="worksheets/other.xml"/></Relationships>"#,
            ),
            ("xl/sharedStrings.xml", "<sst><si><t>初始</t></si></sst>"),
            (
                "xl/worksheets/custom.xml",
                r#"<worksheet><dimension ref="A1:C1"/><sheetData><row r="1"><c r="A1" s="3" t="s"><v>0</v></c><c r="C1"><f>1+1</f><v>2</v></c></row></sheetData><mergeCells><mergeCell ref="A1:B1"/></mergeCells></worksheet>"#,
            ),
            ("xl/worksheets/other.xml", untouched),
            ("xl/styles.xml", "<styleSheet/>"),
        ] {
            zip.start_file(
                name,
                SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated),
            )?;
            zip.write_all(part.as_bytes())?;
        }
        let original = zip.finish()?.into_inner();
        std::fs::write(&path, &original)?;
        let mut file = FileDoc::open(path.clone())?;
        let mut sheets: Vec<Sheet> = serde_json::from_str(&file.text)?;
        assert_eq!(sheets[0].cells["A1"], "初始");
        sheets[0].cells.insert("C1".into(), "3".into());
        assert!(file.save(serde_json::to_string(&sheets)?).is_err());
        assert_eq!(std::fs::read(&path)?, original);
        sheets[0].cells.insert("C1".into(), "2".into());
        sheets[0].cells.insert("A1".into(), "新 & 值".into());
        sheets[0].cells.insert("BI501".into(), "001".into());
        file.save(serde_json::to_string(&sheets)?)?;
        let bytes = std::fs::read(&path)?;
        let (mut zip, _, actual) = load(&bytes)?;
        assert_eq!(actual, sheets);
        assert_eq!(xml(&mut zip, "xl/worksheets/other.xml")?, untouched);
        let sheet = xml(&mut zip, "xl/worksheets/custom.xml")?;
        for expected in [r#"s="3""#, "<f>1+1</f>", r#"<mergeCell ref="A1:B1"/>"#] {
            assert!(sheet.contains(expected));
        }
        sheets[1].cells.insert("C5".into(), "50".into());
        file.save(serde_json::to_string(&sheets)?)?;
        assert_eq!(std::fs::read(dir.path().join("外部.xlsx.bak"))?, original);
        assert_eq!(load(&std::fs::read(path)?)?.2, sheets);
        Ok(())
    }
}

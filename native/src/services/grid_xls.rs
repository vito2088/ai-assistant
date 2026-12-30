//! BIFF8 value editing. Retain workbook globals, formats, formula tokens and
//! unrelated OLE streams. Rebuild only row blocks and sheet stream offsets.
use super::*;
use calamine::{Data, Reader, Xls};
use cfb::CompoundFile;
use std::io::Cursor;

fn word(b: &[u8], i: usize) -> Result<usize> {
    Ok(u16::from_le_bytes(b.get(i..i + 2).context("XLS 记录不完整")?.try_into()?) as usize)
}
fn record(b: &[u8], p: usize) -> Result<(usize, &[u8])> {
    let id = word(b, p)?;
    let n = word(b, p + 2)?;
    Ok((id, b.get(p + 4..p + 4 + n).context("XLS 长度错误")?))
}
fn emit(out: &mut Vec<u8>, id: usize, data: &[u8]) -> Result<()> {
    ensure!(data.len() <= 8224, "XLS 单元格记录过长");
    out.extend((id as u16).to_le_bytes());
    out.extend((data.len() as u16).to_le_bytes());
    out.extend(data);
    Ok(())
}
fn stream(bytes: &[u8]) -> Result<Vec<u8>> {
    let mut file = CompoundFile::open(Cursor::new(bytes))?;
    ensure!(
        !file
            .walk()
            .any(|e| e.name().to_lowercase().contains("digitalsignature")),
        "已签名的工作簿"
    );
    let mut b = vec![];
    file.open_stream("/Workbook")?
        .take((LIMIT + 1) as u64)
        .read_to_end(&mut b)?;
    ensure!(b.len() <= LIMIT, "XLS 过大");
    Ok(b)
}
fn globals(b: &[u8]) -> Result<Vec<(usize, usize)>> {
    ensure!(word(b, 0)? == 0x809 && word(b, 4)? == 0x600, "仅支持 BIFF8");
    let mut p = 0;
    let mut sheets = vec![];
    loop {
        let (id, d) = record(b, p)?;
        match id {
            0x0a => break,
            0x2f => anyhow::bail!("加密工作簿"),
            0x12 if word(d, 0)? != 0 => anyhow::bail!("工作簿受保护"),
            0x85 => {
                ensure!(d.len() >= 8 && d[5] == 0, "不支持图表工作表");
                let offset = u32::from_le_bytes(d[..4].try_into()?) as usize;
                ensure!(
                    offset < b.len() && word(b, offset)? == 0x809,
                    "无效工作表位置"
                );
                sheets.push((offset, p + 4));
            }
            _ => {}
        }
        p += 4 + d.len();
    }
    ensure!(
        !sheets.is_empty() && sheets.iter().all(|(at, _)| *at > p),
        "工作表位置错误"
    );
    Ok(sheets)
}
pub(super) fn read(bytes: &[u8]) -> Result<Vec<Table>> {
    let b = stream(bytes)?;
    let offsets = globals(&b)?;
    let mut tables = vec![];
    for &(at, _) in &offsets {
        let mut t = Table::default();
        let mut p = at + 4 + record(&b, at)?.1.len();
        let mut area = 0;
        let mut maxcol = 0;
        loop {
            let (id, d) = record(&b, p)?;
            match id {
                10 => break,
                0x12 if word(d, 0)? != 0 => anyhow::bail!("受保护的工作表"),
                0x809 | 0x2f => anyhow::bail!("不支持嵌套或加密工作表"),
                6 | 0x203 | 0x204 | 0x205 | 0x27e | 0xfd | 0xd6 | 0xbd => {
                    let r = word(d, 0)?;
                    let c = word(d, 2)?;
                    area = area.max(r + 1);
                    maxcol = maxcol.max(if id == 0xbd {
                        word(d, d.len().saturating_sub(2))?
                    } else {
                        c
                    });
                    ensure!(
                        maxcol < 256 && area * (maxcol + 1) <= 2_000_000,
                        "工作表范围过大"
                    );
                    if id == 6 {
                        t.formulas.insert(address(r, c), "=公式".into());
                    }
                }
                _ => {}
            }
            p += 4 + d.len();
        }
        tables.push(t);
    }
    let mut book = Xls::new(Cursor::new(bytes))?;
    let names = book.sheet_names();
    ensure!(names.len() == tables.len(), "工作表数量异常");
    for (name, t) in names.into_iter().zip(&mut tables) {
        t.name = name.clone();
        let range = book.worksheet_range(&name)?;
        let (r, c) = range.start().unwrap_or_default();
        for (i, j, v) in range.used_cells() {
            let a = address(r as usize + i, c as usize + j);
            let value = v.to_string();
            if value.is_empty() {
                continue;
            }
            if matches!(v, Data::String(_)) && value.parse::<f64>().is_ok() {
                t.literals.insert(a.clone(), true);
            }
            t.cells.insert(a, value);
        }
        let formulas = book.worksheet_formula(&name)?;
        let (r, c) = formulas.start().unwrap_or_default();
        for (i, j, v) in formulas.used_cells() {
            t.formulas
                .insert(address(r as usize + i, c as usize + j), format!("={v}"));
        }
        for m in book.merge_cells_by_sheet_name(&name)? {
            t.merges.push(format!(
                "{}:{}",
                address(m.start.0 as usize, m.start.1 as usize),
                address(m.end.0 as usize, m.end.1 as usize)
            ));
        }
    }
    Ok(tables)
}
type Key = (usize, usize);
fn prefix((r, c): Key, xf: usize) -> Vec<u8> {
    [r, c, xf]
        .into_iter()
        .flat_map(|v| (v as u16).to_le_bytes())
        .collect()
}
fn value_record(key: Key, xf: usize, v: &str, literal: bool) -> Result<Vec<u8>> {
    let mut d = prefix(key, xf);
    let mut out = vec![];
    let numeric = v.parse::<f64>().ok().filter(|n| {
        n.is_finite() && n.to_string() == v && v.bytes().filter(u8::is_ascii_digit).count() <= 15
    });
    let id = if v.is_empty() {
        0x201
    } else if !literal && let Some(n) = numeric {
        d.extend(n.to_le_bytes());
        0x203
    } else {
        let n = v.encode_utf16().count();
        ensure!(n <= 4107, "旧版 XLS 单元格最多写入 4107 个字符");
        d.extend((n as u16).to_le_bytes());
        d.push(1);
        d.extend(v.encode_utf16().flat_map(u16::to_le_bytes));
        0x204
    };
    emit(&mut out, id, &d)?;
    Ok(out)
}
fn patch(b: &[u8], old: &Table, new: &Table) -> Result<Vec<u8>> {
    let mut out = vec![];
    let mut p = 0;
    let mut rows = BTreeMap::<usize, Vec<u8>>::new();
    let mut cells = BTreeMap::<Key, Vec<u8>>::new();
    let mut last = None;
    let mut dim = None;
    let mut insert_at = None;
    loop {
        let (id, d) = record(b, p)?;
        let next = p + 4 + d.len();
        match id {
            0x20b | 0xd7 => {} // Drop optional INDEX/DBCELL offsets; rows are streamed below.
            0x200 => {
                ensure!(d.len() >= 14, "无效工作表范围");
                dim = Some(out.len() + 4);
                out.extend(&b[p..next]);
                insert_at = Some(out.len());
            }
            0x208 => {
                ensure!(d.len() >= 16, "无效行");
                rows.insert(word(d, 0)?, d.to_vec());
            }
            0xbd | 0xbe => {
                ensure!(d.len() >= 8, "无效单元格组");
                let r = word(d, 0)?;
                let first = word(d, 2)?;
                let end = word(d, d.len() - 2)?;
                let stride = if id == 0xbd { 6 } else { 2 };
                ensure!(
                    first <= end && end < 256 && d.len() == 6 + (end - first + 1) * stride,
                    "无效单元格组"
                );
                for j in first..=end {
                    let idx = 4 + (j - first) * stride;
                    let mut body = prefix((r, j), word(d, idx)?);
                    body.extend(&d[idx + 2..idx + stride]);
                    let mut v = vec![];
                    emit(&mut v, if id == 0xbd { 0x27e } else { 0x201 }, &body)?;
                    cells.insert((r, j), v);
                }
            }
            6 | 0x201 | 0x203 | 0x204 | 0x205 | 0x27e | 0xfd | 0xd6 => {
                let key = (word(d, 0)?, word(d, 2)?);
                ensure!(key.1 < 256 && d.len() >= 6, "单元格无效");
                cells.insert(key, b[p..next].to_vec());
                last = Some(key);
            }
            0x207 | 0x221 | 0x4bc | 0x236 => {
                let key = last.context("缺少关联公式")?;
                cells
                    .get_mut(&key)
                    .context("公式位置异常")?
                    .extend(&b[p..next]);
            }
            0x3c if last.is_some() => anyhow::bail!("含分段记录，请用系统应用编辑"),
            0x0a => {
                out.extend(&b[p..]);
                break;
            }
            _ => out.extend(&b[p..next]),
        }
        p = next;
    }
    for a in old.cells.keys().chain(new.cells.keys()) {
        if old.cells.get(a) == new.cells.get(a) {
            continue;
        }
        ensure!(!old.formulas.contains_key(a), "不能修改公式");
        let key = pos(a)?;
        ensure!(key.0 < 65536 && key.1 < 256, "XLS 仅支持 65536 行、256 列");
        let xf = if let Some(v) = cells.get(&key) {
            word(v, 8)?
        } else {
            0
        };
        cells.insert(
            key,
            value_record(
                key,
                xf,
                new.cells.get(a).map_or("", String::as_str),
                new.literals.contains_key(a),
            )?,
        );
    }
    let at = dim.context("缺少工作表范围")?;
    let mut block = vec![];
    let mut data = BTreeMap::<usize, Vec<u8>>::new();
    let mut bounds = (65536usize, 0usize, 256usize, 0usize);
    for ((r, c), v) in cells {
        bounds = (
            bounds.0.min(r),
            bounds.1.max(r + 1),
            bounds.2.min(c),
            bounds.3.max(c + 1),
        );
        let row = rows.entry(r).or_insert_with(|| {
            let mut row = vec![0; 16];
            row[0..2].copy_from_slice(&(r as u16).to_le_bytes());
            row[6..8].copy_from_slice(&255u16.to_le_bytes());
            row[13] = 1;
            row
        });
        let values = data.entry(r).or_default();
        if values.is_empty() {
            row[2..4].copy_from_slice(&(c as u16).to_le_bytes());
        }
        row[4..6].copy_from_slice(&((c + 1) as u16).to_le_bytes());
        values.extend(v);
    }
    if bounds.1 > 0 {
        out[at..at + 4].copy_from_slice(&(bounds.0 as u32).to_le_bytes());
        out[at + 4..at + 8].copy_from_slice(&(bounds.1 as u32).to_le_bytes());
        out[at + 8..at + 10].copy_from_slice(&(bounds.2 as u16).to_le_bytes());
        out[at + 10..at + 12].copy_from_slice(&(bounds.3 as u16).to_le_bytes());
    }
    let ordered: Vec<_> = rows.into_iter().collect();
    for group in ordered.chunks(32) {
        for (_, row) in group {
            emit(&mut block, 0x208, row)?;
        }
        for (r, _) in group {
            if let Some(v) = data.remove(r) {
                block.extend(v);
            }
        }
    }
    let i = insert_at.context("缺少数据区域")?;
    out.splice(i..i, block);
    Ok(out)
}
pub(super) fn write(bytes: &[u8], tables: &[Table]) -> Result<Vec<u8>> {
    let old = read(bytes)?;
    ensure!(old.len() == tables.len(), "工作表数量异常");
    let b = stream(bytes)?;
    let mut order: Vec<_> = globals(&b)?.into_iter().enumerate().collect();
    order.sort_by_key(|(_, p)| p.0);
    let mut out = b[..order[0].1.0].to_vec();
    for (j, &(i, (at, pointer))) in order.iter().enumerate() {
        let end = order.get(j + 1).map_or(b.len(), |(_, v)| v.0);
        ensure!(at < end, "工作表偏移异常");
        let offset = (out.len() as u32).to_le_bytes();
        out[pointer..pointer + 4].copy_from_slice(&offset);
        let before = &old[i];
        let after = &tables[i];
        ensure!(
            before.name == after.name
                && before.formulas == after.formulas
                && before.merges == after.merges,
            "工作表结构改变"
        );
        if before.cells == after.cells {
            let mut sheet = b[at..end].to_vec();
            let mut p = 0;
            while at != out.len() {
                let (id, d) = record(&sheet, p)?;
                if id == 10 {
                    break;
                }
                let next = p + 4 + d.len();
                if id == 0x20b {
                    for k in (p + 20..next).step_by(4) {
                        let prev = u32::from_le_bytes(
                            sheet.get(k..k + 4).context("索引错误")?.try_into()?,
                        ) as usize;
                        if prev > 0 {
                            let updated = prev.checked_sub(at).context("无效行索引")? + out.len();
                            sheet[k..k + 4].copy_from_slice(&(updated as u32).to_le_bytes());
                        }
                    }
                }
                p = next;
            }
            out.extend(sheet);
        } else {
            out.extend(patch(&b[at..end], before, after)?);
        }
    }
    let mut file = CompoundFile::open(Cursor::new(bytes.to_vec()))?;
    {
        let mut writer = file.create_stream("/Workbook")?;
        writer.write_all(&out)?;
        writer.flush()?;
    }
    Ok(file.into_inner().into_inner())
}

#[test]
#[ignore = "Run with temporary third-party BIFF8 fixture"]
fn external_biff_roundtrip() -> Result<()> {
    let dir = std::path::PathBuf::from(std::env::var("ASSISTANT_XLS_TEST")?);
    let source = std::fs::read(dir.join("input.xls"))?;
    let mut t: Vec<Table> = serde_json::from_str(&super::decode(&source, "xls")?)?;
    assert_eq!(t[0].cells["A1"], "原文");
    assert!(t[0].formulas.contains_key("D1"));
    t[0].cells.insert("A1".into(), "更新中文".into());
    t[0].cells.insert("C1".into(), "78.5".into());
    t[0].cells.insert("B310".into(), "新增".into());
    let output = super::save(&source, "xls", &serde_json::to_string(&t)?)?;
    std::fs::write(dir.join("output.xls"), output)?;
    Ok(())
}

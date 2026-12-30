use super::*;
use anyhow::Context;
use std::collections::BTreeMap;
#[path = "grid_xls.rs"]
mod xls;

#[derive(serde::Serialize, serde::Deserialize, Default, Debug)]
struct Table {
    name: String,
    cells: BTreeMap<String, String>,
    formulas: BTreeMap<String, String>,
    merges: Vec<String>,
    #[serde(default)]
    literals: BTreeMap<String, bool>,
    #[serde(flatten)]
    extra: BTreeMap<String, serde_json::Value>,
}
fn address(r: usize, mut c: usize) -> String {
    let mut a = String::new();
    loop {
        a.insert(0, (b'A' + (c % 26) as u8) as char);
        if c < 26 {
            break;
        }
        c = c / 26 - 1;
    }
    format!("{a}{}", r + 1)
}
fn pos(a: &str) -> Result<(usize, usize)> {
    let n = a.find(|c: char| c.is_ascii_digit()).context("无效坐标")?;
    ensure!(
        (1..=3).contains(&n) && a[..n].bytes().all(|b| b.is_ascii_uppercase()),
        "无效列"
    );
    let x = a[..n]
        .bytes()
        .fold(0usize, |v, b| v * 26 + usize::from(b - 64));
    let y = a[n..].parse::<usize>()?;
    ensure!((1..=1048576).contains(&y) && x <= 16384, "超出表格范围");
    Ok((y - 1, x - 1))
}
pub(super) fn decode(bytes: &[u8], kind: &str) -> Result<String> {
    let book = if kind == "xls" {
        xls::read(bytes)?
    } else {
        let (_, src) = Encoding::decode(bytes)?;
        let mut t = Table {
            name: kind.to_uppercase(),
            ..Default::default()
        };
        let csv = parse(&src, kind == "tsv")?;
        for (r, row) in csv.rows.iter().enumerate() {
            for (c, field) in row.fields.iter().enumerate() {
                if !field.value.is_empty() {
                    t.cells.insert(address(r, c), field.value.clone());
                }
            }
        }
        vec![t]
    };
    let text = serde_json::to_string(&book)?;
    ensure!(text.len() <= LIMIT, "表格超过 8 MiB");
    Ok(text)
}
pub(super) fn save(bytes: &[u8], kind: &str, text: &str) -> Result<Vec<u8>> {
    let book: Vec<Table> = serde_json::from_str(text)?;
    ensure!(
        book.iter().all(|s| s.extra.is_empty()),
        "此格式仅支持修改单元格内容"
    );
    let result = if kind == "xls" {
        xls::write(bytes, &book)?
    } else {
        ensure!(book.len() == 1, "仅支持单表");
        let (enc, src) = Encoding::decode(bytes)?;
        enc.encode(&render(&src, kind == "tsv", &book[0])?)?
    };
    ensure!(result.len() <= LIMIT, "表格超过 8 MiB");
    let check: Vec<Table> = serde_json::from_str(&decode(&result, kind)?)?;
    ensure!(
        check.len() == book.len()
            && check.iter().zip(&book).all(|(a, b)| a.name == b.name
                && a.cells == b.cells
                && a.formulas == b.formulas
                && a.merges == b.merges),
        "回读验证失败，未覆盖原件"
    );
    Ok(result)
}
struct Field<'a> {
    raw: &'a str,
    value: String,
}
struct Row<'a> {
    fields: Vec<Field<'a>>,
    end: &'a str,
}
struct Csv<'a> {
    prefix: &'a str,
    sep: u8,
    rows: Vec<Row<'a>>,
}
fn parse(src: &str, tsv: bool) -> Result<Csv<'_>> {
    let b = src.as_bytes();
    let mut start = 0;
    let mut sep = if tsv { b'\t' } else { b',' };
    if !tsv
        && b.len() >= 6
        && b[..4].eq_ignore_ascii_case(b"sep=")
        && b[4].is_ascii()
        && matches!(b[5], 10 | 13)
    {
        sep = b[4];
        start = if b[5..].starts_with(b"\r\n") { 7 } else { 6 };
    } else if !tsv {
        let mut quoted = false;
        let mut count = [0; 3];
        let options = [b',', b';', b'\t'];
        for &v in b {
            if v == 34 {
                quoted = !quoted
            }
            if quoted {
                continue;
            }
            if matches!(v, 10 | 13) {
                break;
            }
            if let Some(j) = options.iter().position(|x| *x == v) {
                count[j] += 1
            }
        }
        for j in 1..3 {
            if count[j] > count[0] {
                sep = options[j];
                count[0] = count[j]
            }
        }
    }
    ensure!(!matches!(sep, 10 | 13 | 34), "无效分隔符");
    let mut i = start;
    let mut rows = vec![];
    let mut total = 0;
    while i < b.len() {
        let mut fields = vec![];
        loop {
            let begin = i;
            let quoted = b.get(i) == Some(&34);
            if quoted {
                i += 1;
                loop {
                    let n = b[i..].iter().position(|&x| x == 34).context("引号未闭合")?;
                    i += n + 1;
                    if b.get(i) != Some(&34) {
                        break;
                    }
                    i += 1;
                }
                ensure!(
                    i == b.len() || b[i] == sep || matches!(b[i], 10 | 13),
                    "无效引号"
                );
            } else {
                while i < b.len() && b[i] != sep && !matches!(b[i], 10 | 13) {
                    i += 1;
                }
            }
            let raw = &src[begin..i];
            let value = if quoted {
                raw[1..raw.len() - 1].replace("\"\"", "\"")
            } else {
                raw.to_string()
            };
            fields.push(Field { raw, value });
            total += 1;
            ensure!(fields.len() <= 16384 && total <= 600000, "表格过大");
            if i == b.len() || b[i] != sep {
                break;
            }
            i += 1;
        }
        let at = i;
        if i < b.len() {
            i += if b[i..].starts_with(b"\r\n") { 2 } else { 1 };
        }
        rows.push(Row {
            fields,
            end: &src[at..i],
        });
    }
    Ok(Csv {
        prefix: &src[..start],
        sep,
        rows,
    })
}
fn render(src: &str, tsv: bool, t: &Table) -> Result<String> {
    let csv = parse(src, tsv)?;
    let sep = csv.sep as char;
    let eol = csv
        .rows
        .iter()
        .map(|r| r.end)
        .find(|e| !e.is_empty())
        .unwrap_or("\r\n");
    let trailing = csv.rows.last().is_some_and(|r| !r.end.is_empty());
    let mut widths: BTreeMap<usize, usize> = BTreeMap::new();
    for a in t.cells.keys() {
        let (r, c) = pos(a)?;
        let w = widths.entry(r).or_default();
        *w = (*w).max(c + 1);
    }
    let len = csv
        .rows
        .len()
        .max(widths.keys().next_back().map_or(0, |r| r + 1));
    let mut out = csv.prefix.to_owned();
    for r in 0..len {
        let row = csv.rows.get(r);
        let width = row
            .map_or(1, |r| r.fields.len())
            .max(*widths.get(&r).unwrap_or(&0));
        ensure!(out.len() + width <= LIMIT, "表格过大");
        for c in 0..width {
            if c > 0 {
                out.push(sep)
            }
            let old = row.and_then(|r| r.fields.get(c));
            let v = t.cells.get(&address(r, c)).map_or("", String::as_str);
            if let Some(f) = old
                && v == f.value
            {
                out.push_str(f.raw);
                continue;
            }
            if v.contains([sep, '\r', '\n', '"'])
                || (!tsv && v.contains([';', ',', '\t']))
                || old.is_some_and(|f| f.raw.starts_with('"'))
            {
                out.push('"');
                out.push_str(&v.replace('"', "\"\""));
                out.push('"');
            } else {
                out.push_str(v)
            }
        }
        if r + 1 < len || trailing {
            out.push_str(row.map(|r| r.end).filter(|s| !s.is_empty()).unwrap_or(eol))
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn delimited_roundtrip() -> Result<()> {
        for enc in [
            Encoding::Bom,
            Encoding::Gbk,
            Encoding::Le,
            Encoding::Be,
            Encoding::Utf8,
        ] {
            for (ext, source, expected) in [
                (
                    "csv",
                    "sep=;\r\n\"编号\";内容\r\n001;\"甲\n乙\"\r\n",
                    "sep=;\r\n\"编号\";内容\r\n001;\"新;\"\"值\"\"\"\r\n",
                ),
                (
                    "tsv",
                    "编号\t内容\n001\t旧",
                    "编号\t内容\n001\t\"新;\"\"值\"\"\"",
                ),
                ("csv", "项,b,c\n001,old,", "项,b,c\n001,\"新;\"\"值\"\"\","),
            ] {
                let original = enc.encode(source)?;
                let mut t: Vec<Table> = serde_json::from_str(&decode(&original, ext)?)?;
                t[0].cells.insert("B2".into(), "新;\"值\"".into());
                let output = save(&original, ext, &serde_json::to_string(&t)?)?;
                assert_eq!(output, enc.encode(expected)?);
            }
        }
        Ok(())
    }
}

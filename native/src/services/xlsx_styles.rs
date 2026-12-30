use super::*;

const BASE: &str = r#"<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><fonts count="1"><font/></fonts><fills count="2"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill></fills><borders count="1"><border/></borders><cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs><cellXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/></cellXfs></styleSheet>"#;

pub(super) type Format = BTreeMap<String, String>;
fn child<'a, 'b>(n: Node<'a, 'b>, name: &str) -> Option<Node<'a, 'b>> {
    n.children().find(|x| x.has_tag_name(name))
}
fn rgb(n: Node) -> Option<String> {
    let v = n.attribute("rgb")?;
    if !v.bytes().all(|b| b.is_ascii_hexdigit()) || !matches!(v.len(), 6 | 8) {
        return None;
    }
    Some(format!("#{}", v[v.len() - 6..].to_ascii_lowercase()))
}
fn id(n: Node, k: &str) -> usize {
    n.attribute(k).and_then(|v| v.parse().ok()).unwrap_or(0)
}
fn nodes<'a, 'b>(root: Node<'a, 'b>, name: &str) -> Vec<Node<'a, 'b>> {
    child(root, name)
        .into_iter()
        .flat_map(|n| n.children())
        .filter(Node::is_element)
        .collect()
}
// Use built-in ids where possible. Keep unfamiliar formats opaque so that
// changing the font or alignment never rewrites a date or accounting format.
const BUILTINS: &[(usize, &str)] = &[
    (1, "0"),
    (2, "0.00"),
    (3, "#,##0"),
    (4, "#,##0.00"),
    (9, "0%"),
    (10, "0.00%"),
];
fn supported(code: &str) -> bool {
    let number = code.strip_suffix('%').unwrap_or(code);
    let (prefix, places) = number.split_once('.').unwrap_or((number, ""));
    matches!(prefix, "0" | "#,##0" | "\"¥\"#,##0")
        && places.len() <= 10
        && places.bytes().all(|b| b == b'0')
}
fn number_code(index: usize, custom: &HashMap<usize, String>) -> String {
    if let Some((_, code)) = BUILTINS.iter().find(|(i, _)| *i == index) {
        return code.to_string();
    }
    custom
        .get(&index)
        .filter(|v| supported(v))
        .cloned()
        .unwrap_or_else(|| format!("id:{index}"))
}
fn custom_codes(root: Node) -> HashMap<usize, String> {
    nodes(root, "numFmts")
        .into_iter()
        .filter_map(|n| Some((id(n, "numFmtId"), n.attribute("formatCode")?.to_owned())))
        .collect()
}
pub(super) fn formats(src: &str) -> Result<Vec<Format>> {
    let doc = Document::parse(src)?;
    let root = doc.root_element();
    let codes = custom_codes(root);
    let fonts = nodes(root, "fonts");
    let fills = nodes(root, "fills");
    let borders = nodes(root, "borders");
    let mut result = vec![];
    for xf in nodes(root, "cellXfs") {
        let mut f = Format::new();
        let index = id(xf, "numFmtId");
        if index != 0 {
            f.insert("number".into(), number_code(index, &codes));
        }
        if let Some(&font) = fonts.get(id(xf, "fontId")) {
            for k in ["b", "i", "u"] {
                if child(font, k)
                    .is_some_and(|n| !matches!(n.attribute("val"), Some("0" | "false" | "none")))
                {
                    f.insert(k.into(), "1".into());
                }
            }
            for k in ["name", "sz"] {
                if let Some(v) = child(font, k).and_then(|n| n.attribute("val")) {
                    f.insert(k.into(), v.into());
                }
            }
            if let Some(v) = child(font, "color").and_then(rgb) {
                f.insert("color".into(), v);
            }
        }
        if let Some(v) = fills
            .get(id(xf, "fillId"))
            .and_then(|n| child(*n, "patternFill"))
            .filter(|n| n.attribute("patternType") == Some("solid"))
            .and_then(|n| child(n, "fgColor"))
            .and_then(rgb)
        {
            f.insert("fill".into(), v);
        }
        if let Some(&border) = borders.get(id(xf, "borderId")) {
            let mut edges = String::new();
            for side in ["left", "top", "right", "bottom"] {
                if child(border, side)
                    .and_then(|n| n.attribute("style"))
                    .is_some_and(|v| v != "none")
                {
                    edges.push(side.chars().next().unwrap());
                }
            }
            if !edges.is_empty() {
                f.insert("edges".into(), edges);
            }
        }
        if let Some(n) = child(xf, "alignment") {
            for k in ["horizontal", "vertical"] {
                if let Some(v) = n.attribute(k) {
                    f.insert(k.into(), v.into());
                }
            }
        }
        result.push(f);
    }
    Ok(result)
}
// Clone an existing style, retaining attributes and children outside the edited properties.
fn element(n: Node, attrs: &[(&str, String)], body: &str) -> String {
    let tag = n.tag_name().name();
    let mut out = format!("<{tag}");
    for a in n.attributes() {
        if !attrs.iter().any(|(k, _)| *k == a.name()) {
            out.push(' ');
            out.push_str(&n.document().input_text()[a.range()]);
        }
    }
    for (k, v) in attrs {
        if !v.is_empty() {
            out.push_str(&format!(" {k}=\"{}\"", quick_xml::escape::escape(v)));
        }
    }
    format!("{out}>{body}</{tag}>")
}
fn raw<'a, 'b>(n: Node<'a, 'b>) -> &'b str {
    &n.document().input_text()[n.range()]
}
fn intern(items: &mut Vec<String>, item: String) -> usize {
    if let Some(i) = items.iter().position(|s| s == &item) {
        return i;
    }
    items.push(item);
    items.len() - 1
}
fn color(v: &str) -> Result<&str> {
    ensure!(
        v.len() == 7 && v.starts_with('#') && v[1..].bytes().all(|b| b.is_ascii_hexdigit()),
        "颜色无效"
    );
    Ok(&v[1..])
}
pub(super) struct Styles {
    src: String,
    codes: HashMap<usize, String>,
    added: Vec<String>,
    fonts: Vec<String>,
    fills: Vec<String>,
    borders: Vec<String>,
    xfs: Vec<String>,
    cache: HashMap<(usize, Format), usize>,
}
impl Styles {
    pub fn open(src: Option<String>) -> Result<Self> {
        let src = src.unwrap_or_else(|| BASE.to_string());
        let doc = Document::parse(&src)?;
        let list = |name| {
            nodes(doc.root_element(), name)
                .into_iter()
                .map(|n| raw(n).to_owned())
                .collect()
        };
        Ok(Self {
            codes: custom_codes(doc.root_element()),
            added: vec![],
            fonts: list("fonts"),
            fills: list("fills"),
            borders: list("borders"),
            xfs: list("cellXfs"),
            cache: HashMap::new(),
            src: src.clone(),
        })
    }
    pub fn update(&mut self, base: usize, old: &Format, new: &Format) -> Result<usize> {
        if let Some(&i) = self.cache.get(&(base, new.clone())) {
            return Ok(i);
        }
        let doc = Document::parse(&self.src)?;
        let root = doc.root_element();
        let xf = *nodes(root, "cellXfs")
            .get(base)
            .context("原单元格样式不可用")?;
        let mut attrs = vec![];
        let changed = |k: &str| old.get(k) != new.get(k);
        if changed("number") {
            let index = match new.get("number") {
                None => 0,
                Some(code) if code.starts_with("id:") => {
                    let index = code[3..].parse::<usize>()?;
                    ensure!(
                        index < 164 || self.codes.contains_key(&index),
                        "原数字格式不存在"
                    );
                    index
                }
                Some(code) => {
                    ensure!(supported(code), "不支持该数字格式");
                    if let Some((i, _)) = BUILTINS.iter().find(|(_, c)| *c == code) {
                        *i
                    } else if let Some((i, _)) = self.codes.iter().find(|(_, v)| *v == code) {
                        *i
                    } else {
                        let i = (164..65536)
                            .find(|k| !self.codes.contains_key(k))
                            .context("数字格式过多")?;
                        self.codes.insert(i, code.clone());
                        self.added.push(format!(
                            r#"<numFmt numFmtId="{i}" formatCode="{}"/>"#,
                            quick_xml::escape::escape(code)
                        ));
                        i
                    }
                }
            };
            attrs.push(("numFmtId", index.to_string()));
            attrs.push(("applyNumberFormat", "1".into()));
        }
        let keys = ["name", "sz", "b", "i", "u", "color"];
        if keys.iter().any(|k| changed(k)) {
            let font = *nodes(root, "fonts")
                .get(id(xf, "fontId"))
                .context("字体不可用")?;
            let mut body = String::new();
            for n in font.children().filter(Node::is_element) {
                let k = n.tag_name().name();
                if !(keys.contains(&k) && changed(k) || k == "scheme" && changed("name")) {
                    body.push_str(raw(n));
                }
            }
            for k in keys {
                if !changed(k) {
                    continue;
                }
                if let Some(v) = new.get(k) {
                    match k {
                        "color" => body.push_str(&format!("<color rgb=\"FF{}\"/>", color(v)?)),
                        "b" | "i" | "u" => body.push_str(&format!("<{k}/>")),
                        _ => body
                            .push_str(&format!("<{k} val=\"{}\"/>", quick_xml::escape::escape(v))),
                    }
                }
            }
            attrs.push((
                "fontId",
                intern(&mut self.fonts, element(font, &[], &body)).to_string(),
            ));
            attrs.push(("applyFont", "1".into()));
        }
        if changed("fill") {
            let fill = if let Some(v) = new.get("fill") {
                intern(
                    &mut self.fills,
                    format!(
                        "<fill><patternFill patternType=\"solid\"><fgColor rgb=\"FF{}\"/><bgColor indexed=\"64\"/></patternFill></fill>",
                        color(v)?
                    ),
                )
            } else {
                0
            };
            attrs.push(("fillId", fill.to_string()));
            attrs.push(("applyFill", "1".into()));
        }
        let mut body = String::new();
        if changed("edges") {
            let edges = new.get("edges").map_or("", String::as_str);
            let mut border = String::from("<border>");
            for side in ["left", "right", "top", "bottom"] {
                if edges.contains(side.chars().next().unwrap()) {
                    border.push_str(&format!(
                        r#"<{side} style="thin"><color auto="1"/></{side}>"#
                    ));
                } else {
                    border.push_str(&format!("<{side}/>"));
                }
            }
            border.push_str("<diagonal/></border>");
            attrs.push(("borderId", intern(&mut self.borders, border).to_string()));
            attrs.push(("applyBorder", "1".into()));
        }
        if changed("horizontal") || changed("vertical") {
            let align =
                ["horizontal", "vertical"].map(|k| (k, new.get(k).cloned().unwrap_or_default()));
            let blank = Document::parse("<alignment/>")?;
            let n = child(xf, "alignment").unwrap_or(blank.root_element());
            body.push_str(&element(n, &align, ""));
            attrs.push(("applyAlignment", "1".into()));
        } else if let Some(n) = child(xf, "alignment") {
            body.push_str(raw(n));
        }
        for n in xf
            .children()
            .filter(|n| n.is_element() && !n.has_tag_name("alignment"))
        {
            body.push_str(raw(n));
        }
        let result = intern(&mut self.xfs, element(xf, &attrs, &body));
        ensure!(result < 64000, "样式数量超限");
        self.cache.insert((base, new.clone()), result);
        Ok(result)
    }
    pub fn finish(self, zip: &mut Archive, parts: &mut HashMap<String, String>) -> Result<()> {
        if self.cache.is_empty() {
            return Ok(());
        }
        let doc = Document::parse(&self.src)?;
        let mut out = self.src.clone();
        for (tag, items) in [
            ("cellXfs", self.xfs),
            ("borders", self.borders),
            ("fills", self.fills),
            ("fonts", self.fonts),
        ] {
            let n = child(doc.root_element(), tag).context("样式表不完整")?;
            out.replace_range(
                n.range(),
                &element(n, &[("count", items.len().to_string())], &items.concat()),
            );
        }
        if !self.added.is_empty() {
            let root = doc.root_element();
            if let Some(n) = child(root, "numFmts") {
                let mut existing: Vec<_> = n
                    .children()
                    .filter(Node::is_element)
                    .map(|x| raw(x).to_owned())
                    .collect();
                existing.extend(self.added);
                out.replace_range(
                    n.range(),
                    &element(
                        n,
                        &[("count", existing.len().to_string())],
                        &existing.concat(),
                    ),
                );
            } else {
                let at = child(root, "fonts").context("缺少字体表")?.range().start;
                out.insert_str(
                    at,
                    &format!(
                        r#"<numFmts count="{}">{}</numFmts>"#,
                        self.added.len(),
                        self.added.concat()
                    ),
                );
            }
        }
        if !zip.file_names().flatten().any(|n| n == "xl/styles.xml") {
            for (path, entry) in [
                (
                    "xl/_rels/workbook.xml.rels",
                    r#"<Relationship Id="rIdAssistantStyles" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>"#,
                ),
                (
                    "[Content_Types].xml",
                    r#"<Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/>"#,
                ),
            ] {
                let mut s = xml(zip, path)?;
                ensure!(
                    !s.contains("rIdAssistantStyles") && !s.contains("/relationships/styles"),
                    "样式路径不支持"
                );
                let pos = s.rfind("</").context("工作簿结构异常")?;
                s.insert_str(pos, entry);
                parts.insert(path.into(), s);
            }
        }
        parts.insert("xl/styles.xml".into(), out);
        Ok(())
    }
}

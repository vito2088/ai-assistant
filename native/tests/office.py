"""Office previews and edit guards in a temporary project."""
from pathlib import Path
import sys
import tempfile
import time
from zipfile import ZipFile

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from assistant import Assistant


def wait(app, op):
    for _ in range(150):
        state = app.call(op)
        if not state["loading"]:
            return state
        time.sleep(.04)
    raise AssertionError(op)


def reject(app, op, **args):
    try:
        app.call(op, **args)
    except RuntimeError:
        return
    raise AssertionError(op)



def sample_pdf():
    objects = [b"<< /Type /Catalog /Pages 2 0 R >>",
               b"<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>"]
    for i in (5, 6):
        objects.append(f"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 420] /Resources << /Font << /F1 7 0 R >> >> /Contents {i} 0 R >>".encode())
    for i in (1, 2):
        stream = (f"0.24 0.31 0.74 rg 40 330 520 6 re f BT /F1 28 Tf 40 273 Td (Project overview) Tj "
                  f"0.18 0.2 0.3 rg /F1 14 Tf 0 -40 Td (Design and development   /   Phase 0{i}) Tj "
                  f"0 -166 Td (Project notes     /     0{i}) Tj ET").encode()
        objects.append(b"<< /Length %d >>\nstream\n" % len(stream) + stream + b"\nendstream")
    objects.append(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>")
    pdf = b"%PDF-1.4\n"
    offsets = [b"0000000000 65535 f \n"]
    for i, obj in enumerate(objects,1):
        offsets.append(b"%010d 00000 n \n" % len(pdf))
        pdf += b"%d 0 obj\n" % i + obj + b"\nendobj\n"
    return pdf + b"xref\n0 8\n" + b"".join(offsets) + b"trailer\n<< /Size 8 /Root 1 0 R >>\nstartxref\n%d\n%%%%EOF\n" % len(pdf)


with tempfile.TemporaryDirectory() as folder, Assistant() as app:
    root = Path(folder)
    (root / "项目概览.pdf").write_bytes(sample_pdf())
    with ZipFile(root / "项目清单.xlsx", "w") as z:
        ns = "http://schemas.openxmlformats.org"
        rel = ns + "/officeDocument/2006/relationships"
        main = ns + "/spreadsheetml/2006/main"
        pkg = ns + "/package/2006/relationships"
        z.writestr("_rels/.rels", f'<Relationships xmlns="{pkg}"><Relationship Id="rId1" Type="{rel}/officeDocument" Target="xl/workbook.xml"/></Relationships>')
        z.writestr("xl/workbook.xml", f'<workbook xmlns="{main}" xmlns:r="{rel}"><sheets><sheet name="项目进度" sheetId="1" r:id="rId1"/><sheet name="统计" sheetId="2" r:id="rId2"/></sheets></workbook>')
        links = "".join(f'<Relationship Id="rId{i}" Type="{rel}/worksheet" Target="worksheets/sheet{i}.xml"/>' for i in (1, 2))
        z.writestr("xl/_rels/workbook.xml.rels", f'<Relationships xmlns="{pkg}">{links}</Relationships>')
        rows = ""
        for i, values in enumerate([["任务", "状态", "负责人", "计划日期"], ["资料整理", "已完成", "李明", "12 月 18 日"], ["界面设计", "进行中", "周青", "12 月 24 日"], ["功能验收", "待开始", "陈晨", "12 月 28 日"]], 1):
            cells = "".join(f'<c r="{col}{i}" t="inlineStr"><is><t>{v}</t></is></c>' for col, v in zip("ABCD", values))
            rows += f'<row r="{i}">{cells}</row>'
        z.writestr("xl/worksheets/sheet1.xml", f'<worksheet xmlns="{main}"><sheetData>{rows}</sheetData></worksheet>')
        z.writestr("xl/worksheets/sheet2.xml", f'<worksheet xmlns="{main}"><sheetData><row r="3"><c r="B3"><v>42</v></c></row></sheetData></worksheet>')
    with ZipFile(root / "说明.docx", "w") as z:
        z.writestr("word/document.xml", '<w:document xmlns:w="word"><w:p><w:r><w:t>项目说明 &amp; 计划</w:t></w:r></w:p></w:document>')
    (root / "清单.csv").write_text('sep=;\n"姓名;编号";状态\n张三;完成', encoding="utf-8-sig")
    (root / "损坏.xlsx").write_bytes(b"invalid")
    app.call("navigate", page="workbench")
    project = app.call("add_project", path=folder)
    app.call("open_project_files", id=project["id"])
    wait(app, "file_browser_state")
    reject(app, "preview_office", name="../项目清单.xlsx")
    reject(app, "select_worksheet", index=0)
    reject(app, "edit_office")
    app.call("preview_office", name="项目清单.xlsx")
    state = wait(app, "office_preview_state")
    assert state["editable"]
    assert state["workbook"]["rows"] == 4 and state["workbook"]["columns"] == 4, state
    assert app.call("list_visible") == []
    time.sleep(.35)
    print("workbook", app.call("screenshot"))
    reject(app, "select_worksheet", index=2)
    app.call("select_worksheet", index=1)
    second = wait(app, "office_preview_state")["workbook"]
    assert second["index"] == 1 and second["first_row"] == 2 and second["first_column"] == 1
    assert app.call("prepare_office_copy") == {"pending":True,"extension":".xlsx"}
    app.call("cancel_file_names")
    assert not list(root.glob("*副本*"))
    app.call("preview_office", name="说明.docx")
    assert wait(app, "office_preview_state")["document"]
    assert app.call("prepare_office_copy")["extension"] == ".docx"
    app.call("cancel_file_names")
    app.call("preview_office", name="损坏.xlsx")
    assert wait(app, "office_preview_state")["failed"]
    reject(app,"prepare_office_copy")
    app.call("close_office_preview")
    app.call("preview_office",name="清单.csv")
    csv_state = wait(app,"office_preview_state")
    assert csv_state["editable"]
    table = csv_state["workbook"]
    assert table["rows"] == 2 and table["columns"] == 2
    app.call("close_office_preview")
    app.call("preview_office", name="项目概览.pdf")
    state = wait(app,"office_preview_state")
    assert state.get("pdf") == {"page":1,"pages":2,"zoom":100},state
    time.sleep(.5)
    print("PDF",app.call("screenshot"))
    reject(app,"set_pdf_view",page=3,zoom=100)
    reject(app,"set_pdf_view",page=1,zoom=400)
    app.call("set_pdf_view",page=2,zoom=125)
    assert wait(app,"office_preview_state")["pdf"] == {"page":2,"pages":2,"zoom":125}
    app.call("close_office_preview")
    assert len(app.call("list_visible")) == 5
    reject(app, "close_office_preview")

"""Run from native/ with xlwt and xlrd installed in a test environment."""
import os
import subprocess
import tempfile
from pathlib import Path

import xlrd
import xlwt

with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    book = xlwt.Workbook()
    sheet = book.add_sheet("数据")
    sheet.write(0, 0, "原文", xlwt.easyxf("font: bold on"))
    sheet.write(0, 1, 2)
    sheet.write(0, 2, 3)
    sheet.write(0, 3, xlwt.Formula("B1+C1"))
    sheet.write_merge(2, 2, 0, 2, "标题")
    book.add_sheet("统计").write(0, 0, "保持不变")
    book.save(str(root / "input.xls"))
    subprocess.run(
        ["cargo", "test", "--locked", "external_biff_roundtrip", "--", "--ignored"],
        env={**os.environ, "ASSISTANT_XLS_TEST": tmp}, check=True,
    )
    before = xlrd.open_workbook(str(root / "input.xls"), formatting_info=True).sheet_by_index(0)
    result = xlrd.open_workbook(str(root / "output.xls"), formatting_info=True)
    after = result.sheet_by_index(0)
    assert result.sheet_names() == ["数据", "统计"]
    assert after.row_values(0)[:3] == ["更新中文", 2, 78.5]
    assert after.cell_value(309, 1) == "新增"
    assert after.cell_xf_index(0, 0) == before.cell_xf_index(0, 0)
    assert after.merged_cells == before.merged_cells
    assert result.sheet_by_index(1).cell_value(0, 0) == "保持不变"

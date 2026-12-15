import { t } from '../../shared/i18n';

const ROW_LIMIT = 300;
const COLUMN_LIMIT = 60;

export function delimitedRows(text: string, delimiter: ',' | '\t') {
  if (delimiter === ',' && /^sep=[;,\t]\r?\n/i.test(text)) {
    const separator = text[4];
    return parseRows(text.slice(text.indexOf('\n') + 1), separator);
  }
  return parseRows(text, delimiter);
}

function parseRows(text: string, delimiter: string) {
  const rows: string[][] = [];
  let row: string[] = [];
  let field = '';
  let quoted = false;
  let truncated = false;
  function endField() {
    if (row.length < COLUMN_LIMIT) row.push(field);
    else truncated = true;
    field = '';
  }

  for (let index = 0; index < text.length; index++) {
    const char = text[index];
    if (quoted) {
      if (char === '"' && text[index + 1] === '"') { field += char; index++; }
      else if (char === '"') quoted = false;
      else field += char;
    } else if (char === '"' && !field) {
      quoted = true;
    } else if (char === delimiter) {
      endField();
    } else if (char === '\r' || char === '\n') {
      if (char === '\r' && text[index + 1] === '\n') index++;
      endField();
      rows.push(row);
      if (rows.length === ROW_LIMIT) return { rows, truncated: truncated || index + 1 < text.length };
      row = [];
    } else {
      field += char;
    }
  }
  if (row.length || field || quoted || (text.length && text.endsWith('"'))) {
    endField();
    rows.push(row);
  }
  return { rows, truncated };
}

function columnName(index: number) {
  let result = '';
  for (let value = index + 1; value > 0; value = Math.floor((value - 1) / 26)) {
    result = String.fromCharCode(65 + (value - 1) % 26) + result;
  }
  return result;
}

export function showTable(host: HTMLElement, rows: string[][], firstRow = 0, firstColumn = 0) {
  const width = rows.reduce((max, row) => Math.max(max, row.length), 0);
  if (!width) {
    host.textContent = t('此文件没有可显示的内容');
    return;
  }
  const table = document.createElement('table');
  const header = table.createTHead().insertRow();
  header.append(document.createElement('th'));
  for (let column = 0; column < width; column++) {
    const cell = document.createElement('th');
    cell.scope = 'col';
    cell.textContent = columnName(firstColumn + column);
    header.append(cell);
  }
  const body = table.createTBody();
  rows.forEach((values, index) => {
    const row = body.insertRow();
    const label = document.createElement('th');
    label.scope = 'row';
    label.textContent = String(firstRow + index + 1);
    row.append(label);
    for (let column = 0; column < width; column++) {
      row.insertCell().textContent = values[column] ?? '';
    }
  });
  host.replaceChildren(table);
}

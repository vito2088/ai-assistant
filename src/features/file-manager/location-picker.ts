import { escapeHtml as esc, getLocale, t } from '../../shared/i18n';
import { svgIcon } from '../../shared/icons';
import type { FileLocations } from './file-api';
import { locationOptions } from './volume-view';

const preference = 'files_default_location';

export function defaultFileLocation() {
  try { return localStorage.getItem(preference) || null; } catch { return null; }
}

export class FileLocationPicker {
  readonly element = document.createElement('div');
  private readonly select = document.createElement('select');
  private readonly label = document.createElement('span');
  private preferredPath = defaultFileLocation();
  private locations?: FileLocations;
  private locale = '';

  constructor(onSaveError: () => void) {
    this.element.className = 'files-location-picker';
    this.label.className = 'files-location-current';
    this.label.setAttribute('aria-hidden', 'true');
    this.element.append(this.select, this.label);
    this.select.addEventListener('change', () => {
      this.preferredPath = this.select.value || null;
      this.renderSelection();
      try {
        if (this.preferredPath === null) localStorage.removeItem(preference);
        else localStorage.setItem(preference, this.preferredPath);
      } catch { onSaveError(); }
    });
  }

  get path() {
    return this.locations ? this.select.value || null : this.preferredPath;
  }

  update(locations?: FileLocations) {
    const locale = getLocale();
    if (this.locations === locations && this.locale === locale) return;
    this.locations = locations;
    this.locale = locale;
    const choices = locationOptions(locations ?? null, true);
    this.select.setAttribute('aria-label', t('打开位置'));
    this.select.innerHTML = choices.map(({ path, label }) => {
      const icon = !path ? 'computer' : path === locations?.downloads ? 'folder' : 'drive';
      return `<option value="${esc(path)}"><span class="files-location-option-icon" aria-hidden="true">${svgIcon(icon)}</span><span>${esc(label)}</span></option>`;
    }).join('');
    this.select.value = choices.find(choice => choice.path === this.preferredPath)?.path ?? '';
    this.renderSelection();
  }

  private renderSelection() {
    const path = this.select.value;
    const drive = /^([a-z]):[\\/]?$/i.exec(path);
    if (drive) this.label.textContent = drive[1].toUpperCase();
    else if (path === '/') this.label.textContent = path;
    else this.label.innerHTML = svgIcon(path ? 'folder' : 'computer');
    this.select.title = this.select.selectedOptions[0]?.text ?? '';
  }
}

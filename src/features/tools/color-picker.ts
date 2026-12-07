import { invoke } from '@tauri-apps/api/core';
import { t, h } from '../../shared/i18n';
import './color-picker.css';

export type PickedColor = { hex: string; r: number; g: number; b: number };
type EyeDropperInstance = { open(): Promise<{ sRGBHex: string }> };

export class ColorPicker {
  picking = false;
  private selected: PickedColor | null = null;
  private recent: PickedColor[] = [];
  private error = '';
  constructor(private changed: () => void, private toast: (text: string) => void) {}

  view() {
    const c = this.selected;
    return `<section class="color-picker-panel" aria-label="${h('屏幕取色')}">
      <div class="color-picker-intro"><span class="color-picker-demo" style="--picked-color:${c?.hex ?? '#7164D7'}" aria-hidden="true"></span><div><strong>${h('屏幕取色')}</strong><p class="tool-hint">${h('选取屏幕任意位置，自动复制 HEX 色值，可直接粘贴。')}</p></div></div>
      <button type="button" class="capture-launch" data-action="tool-pick-color" ${this.picking ? 'disabled' : ''}>${h(this.picking ? '正在取色…' : '开始取色')}</button>
      <p class="tool-hint">${h('Windows 下滚轮向上放大、向下缩小；左键复制，右键或 Esc 取消。')}</p>
      <div aria-live="polite">${this.error ? `<p class="tool-error" role="alert">${h('取色失败：{0}', [this.error])}</p>` : ''}${c ? `<div class="color-picker-result"><span class="color-picker-swatch" style="--picked-color:${c.hex}" aria-hidden="true"></span><div><code>${c.hex}</code><small>RGB ${c.r}, ${c.g}, ${c.b}</small></div><button type="button" class="capture-secondary" data-action="tool-copy-color" data-hex="${c.hex}" aria-label="${h('复制色值')}">${h('复制')}</button></div>` : ''}</div>
      ${this.recent.length ? `<div class="color-picker-recent"><span>${h('最近取色')}</span><div>${this.recent.map(color => `<button type="button" data-action="tool-copy-color" data-hex="${color.hex}" style="--picked-color:${color.hex}" title="${color.hex}" aria-label="${h('复制 {0}', [color.hex])}"></button>`).join('')}</div></div>` : ''}
    </section>`;
  }

  async pick() {
    if (this.picking) return;
    this.picking = true; this.error = '';
    try {
      let color: PickedColor | null;
      if ('__TAURI_INTERNALS__' in window) {
        this.changed();
        color = await invoke<PickedColor | null>('screen_pick_color');
      } else {
        const EyeDropper = (window as Window & { EyeDropper?: new () => EyeDropperInstance }).EyeDropper;
        if (!EyeDropper) throw new Error(t('当前环境不支持屏幕取色，请使用桌面版。'));
        // Browser open must stay in the original user gesture, before any await.
        const pending = new EyeDropper().open();
        this.changed();
        const { sRGBHex } = await pending;
        const hex = sRGBHex.toUpperCase();
        color = {hex, r:parseInt(hex.slice(1,3),16), g:parseInt(hex.slice(3,5),16), b:parseInt(hex.slice(5,7),16)};
        await navigator.clipboard.writeText(hex);
      }
      if (color) {
        this.selected = color;
        this.recent = [color, ...this.recent.filter(c => c.hex !== color.hex)].slice(0,8);
        this.toast(t('已复制 {0}', [color.hex]));
      }
    } catch (error) {
      if (!(error instanceof DOMException && error.name === 'AbortError')) {
        this.error = t(error instanceof Error ? error.message : String(error));
        this.toast(t('取色失败：{0}', [this.error]));
      }
    } finally { this.picking = false; this.changed(); }
  }

  async copy(hex: string) {
    if (!/^#[0-9A-F]{6}$/i.test(hex)) return;
    try {
      if ('__TAURI_INTERNALS__' in window) await invoke('copy_color', {hex});
      else await navigator.clipboard.writeText(hex);
      this.toast(t('已复制 {0}', [hex]));
    } catch (error) { this.toast(t('复制失败：{0}', [String(error)])); }
  }
}

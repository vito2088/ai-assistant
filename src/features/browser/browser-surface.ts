import { present, type BrowserBounds } from './browser-api';

export class BrowserSurface {
  private viewport: HTMLElement | null = null;
  private suggestions: HTMLElement | null = null;
  private id: number | null = null;
  private frame = 0;
  private pending = false;
  // Native tabs can outlive the frontend during a reload. Sync even the first hide.
  private presented: string | undefined;
  private readonly resize = new ResizeObserver(() => this.schedule());

  constructor(private readonly report: (error: unknown) => void) {
    window.addEventListener('resize', () => this.schedule());
    document.addEventListener('visibilitychange', () => this.schedule());
    new MutationObserver(() => {
      if (this.viewport) this.schedule();
    }).observe(document.body, { subtree: true, childList: true, attributes: true, attributeFilter: ['open'] });
  }

  show(viewport: HTMLElement | null, id: number | null) {
    if (this.viewport !== viewport) {
      this.resize.disconnect();
      this.viewport = viewport;
      this.suggestions = viewport?.parentElement?.querySelector<HTMLElement>('#browser-suggestions') ?? null;
      if (viewport) this.resize.observe(viewport);
      if (this.suggestions) this.resize.observe(this.suggestions);
    }
    this.id = id;
    if (id === null) this.sync();
    else this.schedule();
  }

  private schedule() {
    if (this.frame) return;
    this.frame = requestAnimationFrame(() => {
      this.frame = 0;
      this.sync();
    });
  }

  private sync() {
    if (this.pending) return;
    const rect = this.viewport?.isConnected && document.visibilityState === 'visible' && !document.querySelector('dialog[open]')
      ? this.viewport.getBoundingClientRect() : null;
    const bounds: BrowserBounds | null = rect && rect.width > 1 && rect.height > 1 ? {
      x: Math.ceil(rect.x), y: Math.ceil(rect.y),
      width: Math.floor(rect.right) - Math.ceil(rect.x), height: Math.floor(rect.bottom) - Math.ceil(rect.y),
    } : null;
    // The child WebView sits above the shell regardless of CSS z-index.
    // Keep its layout fixed and exclude only the portion under the dropdown.
    if (bounds && this.suggestions && !this.suggestions.hidden) {
      const menu = this.suggestions.getBoundingClientRect();
      if (menu.bottom > bounds.y && menu.width && menu.height) {
        bounds.overlay = {
          x: menu.left - bounds.x, y: menu.top - bounds.y,
          width: menu.width, height: menu.height,
        };
      }
    }
    const id = bounds ? this.id : null;
    const key = id === null ? 'hidden' : JSON.stringify({ id, bounds });
    if (key === this.presented) return;
    this.presented = key;
    this.pending = true;
    void present(id, id === null ? null : bounds).catch(this.report).finally(() => {
      this.pending = false;
      this.sync();
    });
  }
}

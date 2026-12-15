import { defineConfig } from 'vite';
import { readdir, readFile } from 'node:fs/promises';
import { createRequire } from 'node:module';
import { dirname, join } from 'node:path';

const require = createRequire(import.meta.url);

export default defineConfig({
  plugins: [{
    name: 'pdf-preview-assets',
    apply: 'build',
    async generateBundle() {
      const root = dirname(require.resolve('pdfjs-dist/package.json'));
      for (const directory of ['cmaps', 'standard_fonts']) {
        const path = join(root, directory);
        for (const name of await readdir(path)) {
          this.emitFile({ type: 'asset', fileName: `pdf-assets/${directory}/${name}`, source: await readFile(join(path, name)) });
        }
      }
      this.emitFile({ type: 'asset', fileName: 'pdf-assets/LICENSE', source: await readFile(join(root, 'LICENSE')) });
    },
  }],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    watch: { ignored: ['**/.tmp-edge-profile/**', '**/src-tauri/target/**'] },
  },
  envPrefix: ['VITE_', 'TAURI_ENV_*'],
  build: { target: process.env.TAURI_ENV_PLATFORM === 'windows' ? 'chrome105' : 'safari13', rollupOptions: { input: { main: 'index.html', ...((process.env.TAURI_ENV_PLATFORM ?? (process.platform === 'win32' ? 'windows' : process.platform)) === 'windows' ? {} : { systemCapture: 'system-capture.html' }), pinned: 'capture-pin.html', reminder: 'reminder.html' } } },
});

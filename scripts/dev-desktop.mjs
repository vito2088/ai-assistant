import { execFile } from 'node:child_process';
import { createHash } from 'node:crypto';
import { once } from 'node:events';
import { readFile, realpath } from 'node:fs/promises';
import { createServer as createPipe } from 'node:net';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { promisify } from 'node:util';
import tauri from '@tauri-apps/cli';
import { createServer } from 'vite';

const root = fileURLToPath(new URL('../', import.meta.url));
const runFile = promisify(execFile);

const configFile = new URL('../src-tauri/tauri.local-dev.conf.json', import.meta.url);

async function claimWindowsBuild() {
  const target = resolve(root, 'src-tauri', process.env.CARGO_TARGET_DIR || 'target');
  const canonicalTarget = await realpath(target).catch(error => {
    if (error.code === 'ENOENT') return target;
    throw error;
  });
  const executable = resolve(canonicalTarget, process.env.CARGO_BUILD_TARGET || '', 'debug', 'my-assistant.exe');
  const key = createHash('sha256').update(executable.toLowerCase()).digest('hex');
  const lock = createPipe(socket => socket.end());
  try {
    await once(lock.listen(`\\\\.\\pipe\\my-assistant-dev-${key}`), 'listening');
  } catch (error) {
    if (error.code === 'EADDRINUSE') {
      console.log('这个开发版正在启动或已经运行。请使用现有窗口。');
      return null;
    }
    throw error;
  }

  try {
    // Windows keeps a running executable locked, including copies launched outside this script.
    const { stdout } = await runFile('powershell.exe', [
      '-NoProfile', '-NonInteractive', '-Command',
      "Get-Process | Where-Object { $_.ProcessName -eq 'my-assistant' -and $_.Path -eq $env:MY_ASSISTANT_DEV_EXE } | Select-Object -First 1 -ExpandProperty Id",
    ], { windowsHide: true, env: { ...process.env, MY_ASSISTANT_DEV_EXE: executable } });
    if (stdout.trim()) {
      console.log('开发版已经运行。需要重新编译时，请先从托盘退出当前开发版。');
      lock.close();
      return null;
    }
    return lock;
  } catch (error) {
    lock.close();
    throw error;
  }
}

async function launch() {
  const lock = process.platform === 'win32' ? await claimWindowsBuild() : undefined;
  if (lock === null) return;
  try {
    await import('./prepare-ocr.mjs');
    const { build } = JSON.parse(await readFile(configFile, 'utf8'));
    const devUrl = new URL(build.devUrl);
    const server = await createServer({
      root,
      server: { host: devUrl.hostname, port: Number(devUrl.port), strictPort: false },
    });

    try {
      await server.listen();
      const address = server.httpServer?.address();
      if (!address || typeof address === 'string') throw new Error('Unable to determine the frontend server port.');
      devUrl.port = String(address.port);
      server.printUrls();

      // Start Tauri only after Vite has bound its port. Tauri uses this server for the lifetime of the command.
      const override = JSON.stringify({ build: { beforeDevCommand: null, devUrl: devUrl.href } });
      await tauri.run(['dev', '--config', fileURLToPath(configFile), '--config', override, '--', '--locked'], 'npm run dev:desktop');
    } finally {
      await server.close();
    }
  } finally {
    lock?.close();
  }
}

await launch();

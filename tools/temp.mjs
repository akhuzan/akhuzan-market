// 测试用的临时夹：用它的程序一结束（做完、出错、被中断或被强行关掉）就删。
// 旁边留一个小看守等着，因为浏览器与服务器关掉的那一刻还在往里写，本进程自己也可能来不及收尾。
import { spawn } from 'node:child_process';
import { mkdtempSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

// 界面测试用的浏览器：不带窗口的 chrome-headless-shell，不去起使用者自己的 Chrome（那样每回都在程序坞里冒一下）。不在 PATH 里就用 CHROME 指明。
export const CHROME = process.env.CHROME || 'chrome-headless-shell';

const WATCH = 'while kill -0 "$1" 2>/dev/null; do sleep 1; done; pkill -f "user-data-dir=$2"; pkill -f "config $2/config.toml"; sleep 2; rm -rf -- "$2"';
export function temp(prefix) {
  const dir = mkdtempSync(join(tmpdir(), prefix));
  spawn('/bin/sh', ['-c', WATCH, 'sh', String(process.pid), dir], { detached: true, stdio: 'ignore' }).unref();
  return dir;
}

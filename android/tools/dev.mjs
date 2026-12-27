#!/usr/bin/env node
// 调应用用的本机环境：把 build-site.mjs 做好的页面与演示服务器并在一个地址上。
//   node tools/dev.mjs --site <做好的页面目录> --api http://127.0.0.1:8790 [--port 8791] [--rpc http://127.0.0.1:8792] [--tls <证书> <钥>]
//   浏览器里打开 /__phone 是一台手机样机（phone.html）；直接打开各页也是应用的样子（外壳的能力由 site/pre.js 的替身顶着）；带 --tls 时给模拟器用，地址写成正式站的。
import { createServer as http, request } from 'node:http'; import { createServer as https } from 'node:https'; import { readFileSync, existsSync, statSync } from 'node:fs'; import { join, extname, dirname } from 'node:path'; import { fileURLToPath } from 'node:url';
const arg = (k, d) => { const i = process.argv.indexOf(k); return i > 0 ? process.argv[i + 1] : d; }, site = arg('--site'), api = new URL(arg('--api')), rpc = arg('--rpc') && new URL(arg('--rpc')), tls = process.argv.indexOf('--tls');
const MIME = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript; charset=utf-8', '.css': 'text/css; charset=utf-8', '.json': 'application/json', '.svg': 'image/svg+xml', '.png': 'image/png', '.woff2': 'font/woff2' };
/* --lag 毫秒：接口慢这么多才答，照着手机上的网络看切换顺不顺 */
const lag = +arg('--lag', 0), pass = (to, req, res, path) => lag && /^\/(api|img)\//.test(path) ? void setTimeout(() => through(to, req, res, path), lag * (.6 + Math.random() * .8)) : through(to, req, res, path);
const through = (to, req, res, path) => { const r = request({ host: to.hostname, port: to.port, method: req.method, path, headers: { ...req.headers, host: to.host } }, x => { res.writeHead(x.statusCode, x.headers); x.pipe(res); }); r.on('error', () => { res.writeHead(502); res.end(); }); req.pipe(r); };
const serve = (req, res) => {
  const u = new URL(req.url, 'http://x'), p = decodeURIComponent(u.pathname);
  if (p === '/__phone') { res.writeHead(200, { 'content-type': MIME['.html'] }); const here = dirname(fileURLToPath(import.meta.url)); return res.end(readFileSync(join(here, 'phone.html'), 'utf8').replace('__WORDS__', () => readFileSync(join(here, '../site/words.json'), 'utf8'))); }
  if (p === '/__who' && arg('--who')) return pass(new URL(arg('--who')), req, res, '/');
  if (p.startsWith('/__rpc') && rpc) return pass(rpc, req, res, '/');
  if (/^\/(api|data|img)\//.test(p) || !site) return pass(api, req, res, req.url);
  let f = join(site, p.endsWith('/') ? p + 'index.html' : p); if (!f.startsWith(site) || !existsSync(f) || !statSync(f).isFile()) return pass(api, req, res, req.url);
  res.writeHead(200, { 'content-type': MIME[extname(f)] || 'text/plain; charset=utf-8', 'cache-control': 'no-store' }); res.end(readFileSync(f));
};
(tls > 0 ? https({ cert: readFileSync(process.argv[tls + 1]), key: readFileSync(process.argv[tls + 2]) }, serve) : http(serve)).listen(+arg('--port', 8791), '127.0.0.1');
